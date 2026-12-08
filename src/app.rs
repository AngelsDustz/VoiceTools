//! The Elm Architecture: `State`, `Message`, `update`, `view`, `subscription`.
//! `update` and `view` are pure; all I/O lives behind `Task`s and `Subscription`s.

use crate::audio::{self, DeviceChoice, InputDevice};
use crate::domain::{
    notes::PitchFormat,
    range::Range,
    targets::{TargetUnit, Targets},
};
use crate::dsp::{
    Analysis,
    smoothing::{self, PitchTracker},
};
use crate::storage::config::{self, Config};
use crate::ui::{style, tabs, theme::AppTheme};
use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};

/// ~ 94 frames/s at 48 kHz with HOP=512, so ~ 10 s of history.
pub const HISTORY_LEN: usize = 900;
/// Formant trail length for the vowel-space plot, and median window for the numbers.
pub const FORMANT_TRAIL_LEN: usize = 60;
pub const FORMANT_MEDIAN_N: usize = 7;
/// Weight of each new frame in the brightness moving average.
const BRIGHTNESS_ALPHA: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Overview,
    Pitch,
    Resonance,
    Range,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::Pitch,
        Tab::Resonance,
        Tab::Range,
        Tab::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Pitch => "Pitch",
            Tab::Resonance => "Resonance",
            Tab::Range => "Range",
            Tab::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Stopped,
    Starting,
    Listening { device: String, sample_rate: u32 },
    Error(String),
}

#[derive(Debug, Clone)]
pub struct State {
    pub tab: Tab,
    pub listening: bool,
    pub status: Status,
    pub latest: Analysis,
    /// Filters raw pitch before it reaches readouts, graphs and range.
    pub pitch_tracker: PitchTracker,
    pub pitch_history: Vec<Option<f32>>,
    /// Smoothed brightness per frame (`None` when unvoiced), aligned with `pitch_history`.
    pub brightness_history: Vec<Option<f32>>,
    /// Level per frame in dBFS, aligned with `pitch_history`.
    pub level_history: Vec<f32>,
    pub formant_trail: Vec<[f32; 3]>,
    pub centroid_ema: Option<f32>,
    pub range: Range,
    pub targets: Targets,
    /// Saved input device id; `None` = system default.
    pub input_device: Option<String>,
    pub theme: AppTheme,
    pub pitch_format: PitchFormat,
    pub target_unit: TargetUnit,
    pub devices: Vec<InputDevice>,
    /// Capture waits for the saved config so it opens the right device first time.
    pub config_loaded: bool,
    /// Transient message for the footer (e.g. config problems).
    pub notice: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tab: Tab::default(),
            listening: true,
            status: Status::Starting,
            latest: Analysis::default(),
            pitch_tracker: PitchTracker::default(),
            pitch_history: Vec::new(),
            brightness_history: Vec::new(),
            level_history: Vec::new(),
            formant_trail: Vec::new(),
            centroid_ema: None,
            range: Range::default(),
            targets: Targets::default(),
            input_device: None,
            theme: AppTheme::default(),
            pitch_format: PitchFormat::default(),
            target_unit: TargetUnit::default(),
            devices: Vec::new(),
            config_loaded: false,
            notice: None,
        }
    }
}

impl State {
    /// Median-smoothed formants, shown only while the current frame has formants.
    pub fn smoothed_formants(&self) -> Option<[f32; 3]> {
        self.latest.formants?;
        smoothing::median_formants(&self.formant_trail, FORMANT_MEDIAN_N)
    }

    /// Brightness 0..=100, shown only while the current frame is voiced.
    pub fn brightness(&self) -> Option<f32> {
        self.latest.centroid_hz?;
        self.centroid_ema.map(crate::domain::brightness::score)
    }

    pub fn to_config(&self) -> Config {
        Config {
            targets: self.targets.clone(),
            input_device: self.input_device.clone(),
            theme: self.theme,
            pitch_format: self.pitch_format,
            target_unit: self.target_unit,
            ..Config::default()
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    TabSelected(Tab),
    ToggleListening,
    ResetSession,
    Audio(audio::Event),
    ConfigLoaded(Config, Option<String>),
    TargetLowChanged(f32),
    TargetHighChanged(f32),
    /// Slider released: persist the settings.
    TargetsCommitted,
    ResetTargets,
    ConfigSaved(Result<(), String>),
    DevicesLoaded(Vec<InputDevice>),
    RefreshDevices,
    DeviceSelected(DeviceChoice),
    ThemeSelected(AppTheme),
    PitchFormatSelected(PitchFormat),
    TargetUnitSelected(TargetUnit),
}

/// Append, dropping the oldest entries beyond `HISTORY_LEN`.
fn push_bounded<T>(v: &mut Vec<T>, item: T) {
    v.push(item);
    if v.len() > HISTORY_LEN {
        let excess = v.len() - HISTORY_LEN;
        v.drain(..excess);
    }
}

fn list_devices() -> Task<Message> {
    Task::perform(
        async { audio::list_input_devices() },
        Message::DevicesLoaded,
    )
}

fn load_config() -> Task<Message> {
    // The file is tiny, so a plain read inside the task is fine.
    Task::perform(
        async {
            match config::default_path() {
                Some(p) => config::load(&p),
                None => (
                    Config::default(),
                    Some("No config directory available".into()),
                ),
            }
        },
        |(c, e)| Message::ConfigLoaded(c, e),
    )
}

fn save_config(cfg: Config) -> Task<Message> {
    Task::perform(
        async move {
            let path = config::default_path().ok_or("No config directory available")?;
            config::save(&path, &cfg).map_err(|e| format!("Could not save config: {e}"))
        },
        Message::ConfigSaved,
    )
}

pub fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::TabSelected(tab) => state.tab = tab,
        Message::ToggleListening => {
            state.listening = !state.listening;
            state.status = if state.listening {
                Status::Starting
            } else {
                Status::Stopped
            };
            if !state.listening {
                state.latest = Analysis::default();
                state.pitch_tracker = PitchTracker::default();
            }
        }
        Message::ResetSession => {
            state.range = Range::default();
            state.pitch_history.clear();
            state.brightness_history.clear();
            state.level_history.clear();
            state.formant_trail.clear();
            state.centroid_ema = None;
            state.pitch_tracker = PitchTracker::default();
        }
        Message::ConfigLoaded(cfg, problem) => {
            state.targets = cfg.targets.sanitized();
            state.input_device = cfg.input_device;
            state.theme = cfg.theme;
            state.pitch_format = cfg.pitch_format;
            state.target_unit = cfg.target_unit;
            state.config_loaded = true;
            state.notice = problem;
        }
        Message::TargetLowChanged(hz) => state.targets.set_low(hz),
        Message::TargetHighChanged(hz) => state.targets.set_high(hz),
        Message::TargetsCommitted => return save_config(state.to_config()),
        Message::ResetTargets => {
            state.targets = Targets::default();
            return save_config(state.to_config());
        }
        Message::ConfigSaved(result) => state.notice = result.err(),
        Message::ThemeSelected(theme) => {
            state.theme = theme;
            return save_config(state.to_config());
        }
        Message::PitchFormatSelected(format) => {
            state.pitch_format = format;
            return save_config(state.to_config());
        }
        Message::TargetUnitSelected(unit) => {
            state.target_unit = unit;
            return save_config(state.to_config());
        }
        Message::DevicesLoaded(devices) => state.devices = devices,
        Message::RefreshDevices => return list_devices(),
        Message::DeviceSelected(choice) => {
            if choice.id != state.input_device {
                state.input_device = choice.id;
                // Changing the subscription's device restarts capture on the new one.
                state.latest = Analysis::default();
                state.pitch_tracker = PitchTracker::default();
                state.notice = None;
                if state.listening {
                    state.status = Status::Starting;
                }
                return save_config(state.to_config());
            }
        }
        // Ignore late events from a worker that has already been stopped.
        Message::Audio(_) if !state.listening => {}
        Message::Audio(audio::Event::Notice(n)) => state.notice = Some(n),
        Message::Audio(audio::Event::Started {
            device,
            sample_rate,
        }) => {
            state.status = Status::Listening {
                device,
                sample_rate,
            };
        }
        Message::Audio(audio::Event::Error(e)) => {
            state.status = Status::Error(e);
            state.listening = false;
        }
        Message::Audio(audio::Event::Frame(mut a)) => {
            a.pitch_hz = state.pitch_tracker.push(a.pitch_hz);
            if let Some(hz) = a.pitch_hz {
                state.range.observe(hz);
            }
            if let Some(f) = a.formants {
                state.formant_trail.push(f);
                if state.formant_trail.len() > FORMANT_TRAIL_LEN {
                    state.formant_trail.remove(0);
                }
            }
            if let Some(c) = a.centroid_hz {
                state.centroid_ema = Some(smoothing::ema(state.centroid_ema, c, BRIGHTNESS_ALPHA));
            }
            let brightness = a
                .centroid_hz
                .and(state.centroid_ema)
                .map(crate::domain::brightness::score);
            push_bounded(&mut state.pitch_history, a.pitch_hz);
            push_bounded(&mut state.brightness_history, brightness);
            push_bounded(&mut state.level_history, a.level_db);
            state.latest = a;
        }
    }
    Task::none()
}

fn tab_bar(state: &State) -> Element<'_, Message> {
    Tab::ALL
        .iter()
        .fold(row![].spacing(style::SP_2), |r, &t| {
            let active = t == state.tab;
            r.push(
                column![
                    button(text(t.label()).size(style::T_BODY).center())
                        .width(120)
                        .padding([style::SP_2, style::SP_4])
                        .style(style::tab_button(active))
                        .on_press(Message::TabSelected(t)),
                    container(Space::new())
                        .width(Length::Fill)
                        .height(3)
                        .style(style::tab_indicator(active)),
                ]
                .width(120)
                .spacing(style::SP_1),
            )
        })
        .into()
}

fn top_bar(state: &State) -> Element<'_, Message> {
    let (dot, label): (fn(&Theme) -> iced::Color, String) = match &state.status {
        Status::Stopped => (style::volume_color, "Stopped".into()),
        Status::Starting => (style::brightness_color, "Starting microphone…".into()),
        Status::Listening {
            device,
            sample_rate,
        } => (style::good_color, format!("{device} · {sample_rate} Hz")),
        Status::Error(e) => (style::bad_color, format!("Error: {e}")),
    };
    let status = container(
        row![
            container(Space::new())
                .width(10)
                .height(10)
                .style(style::swatch(dot)),
            text(label).size(style::T_LABEL),
        ]
        .spacing(style::SP_2)
        .align_y(Alignment::Center),
    )
    .padding([style::SP_1 + 2.0, style::SP_3])
    .style(style::chip);

    row![
        text("VoiceTools").size(style::T_HEADLINE),
        status,
        Space::new().width(Length::Fill),
        button(text("Reset").size(style::T_BODY))
            .padding([style::SP_2, style::SP_4])
            .style(style::outlined_button)
            .on_press(Message::ResetSession),
        button(text(if state.listening { "Stop" } else { "Start" }).size(style::T_BODY))
            .padding([style::SP_2, style::SP_6])
            .style(style::filled_button)
            .on_press(Message::ToggleListening),
    ]
    .spacing(style::SP_4)
    .align_y(Alignment::Center)
    .into()
}

pub fn view(state: &State) -> Element<'_, Message> {
    let body: Element<'_, Message> = match state.tab {
        Tab::Overview => tabs::overview::view(state),
        other => {
            let inner = match other {
                Tab::Pitch => tabs::pitch::view(state),
                Tab::Resonance => tabs::resonance::view(state),
                Tab::Range => tabs::range::view(state),
                _ => tabs::settings::view(state),
            };
            container(inner)
                .padding(style::SP_6)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(style::card)
                .into()
        }
    };

    let mut page = column![top_bar(state), tab_bar(state), body].spacing(style::SP_4);
    if let Some(notice) = &state.notice {
        page = page.push(
            container(text(notice.clone()).size(style::T_BODY))
                .padding([style::SP_2, style::SP_4])
                .width(Length::Fill)
                .style(style::chip),
        );
    }
    container(page)
        .padding(style::SP_4)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub fn subscription(state: &State) -> Subscription<Message> {
    if state.listening && state.config_loaded {
        audio::subscription(state.input_device.clone()).map(Message::Audio)
    } else {
        Subscription::none()
    }
}

fn boot() -> (State, Task<Message>) {
    (
        State::default(),
        Task::batch([load_config(), list_devices()]),
    )
}

pub fn run() -> iced::Result {
    iced::application(boot, update, view)
        .title("VoiceTools")
        .subscription(subscription)
        .theme(|s: &State| s.theme.to_iced())
        .antialiasing(true)
        .window_size((1180.0, 760.0))
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(hz: Option<f32>) -> Message {
        Message::Audio(audio::Event::Frame(Analysis {
            pitch_hz: hz,
            ..Analysis::default()
        }))
    }

    /// Enough identical frames for the pitch tracker to lock on or let go.
    fn settle(s: &mut State, hz: Option<f32>) {
        for _ in 0..4 {
            let _ = update(s, frame(hz));
        }
    }

    #[test]
    fn pitch_spike_does_not_widen_range_or_reach_the_graph() {
        let mut s = State::default();
        settle(&mut s, Some(200.0));
        let _ = update(&mut s, frame(Some(65.0)));
        assert_eq!(s.range.min_hz, Some(200.0));
        assert_eq!(s.latest.pitch_hz, Some(200.0));
        assert_eq!(s.pitch_history.last(), Some(&Some(200.0)));
    }

    #[test]
    fn config_loaded_applies_sanitized_targets_and_notice() {
        let mut s = State::default();
        let mut cfg = Config::default();
        cfg.targets.pitch_hz = (500.0, 20.0); // hand-edited nonsense
        let _ = update(
            &mut s,
            Message::ConfigLoaded(cfg, Some("Bad config".into())),
        );
        assert_eq!(s.targets.pitch_hz, (80.0, 400.0));
        assert_eq!(s.notice.as_deref(), Some("Bad config"));
    }

    #[test]
    fn target_sliders_keep_order_and_reset_restores_default() {
        let mut s = State::default();
        let _ = update(&mut s, Message::TargetLowChanged(390.0));
        assert!(s.targets.pitch_hz.0 <= s.targets.pitch_hz.1);
        let _ = update(&mut s, Message::ResetTargets);
        assert_eq!(s.targets, Targets::default());
    }

    #[test]
    fn save_result_sets_or_clears_notice() {
        let mut s = State::default();
        let _ = update(&mut s, Message::ConfigSaved(Err("disk full".into())));
        assert_eq!(s.notice.as_deref(), Some("disk full"));
        let _ = update(&mut s, Message::ConfigSaved(Ok(())));
        assert_eq!(s.notice, None);
    }

    #[test]
    fn formants_and_brightness_are_smoothed_and_gated_on_voicing() {
        let mut s = State::default();
        let voiced = |f1: f32, c: f32| {
            Message::Audio(audio::Event::Frame(Analysis {
                pitch_hz: Some(200.0),
                formants: Some([f1, 1200.0, 2600.0]),
                centroid_hz: Some(c),
                ..Analysis::default()
            }))
        };
        for f1 in [700.0, 705.0, 950.0, 695.0, 702.0] {
            let _ = update(&mut s, voiced(f1, 1000.0));
        }
        assert_eq!(s.smoothed_formants().unwrap()[0], 702.0); // outlier rejected
        assert!(s.brightness().is_some());
        let _ = update(&mut s, frame(None)); // unvoiced: hide readouts, keep history
        assert!(s.smoothed_formants().is_none() && s.brightness().is_none());
        assert_eq!(s.formant_trail.len(), 5);
        let _ = update(&mut s, Message::ResetSession);
        assert!(s.formant_trail.is_empty() && s.centroid_ema.is_none());
    }

    #[test]
    fn formant_trail_is_bounded() {
        let mut s = State::default();
        for _ in 0..FORMANT_TRAIL_LEN + 10 {
            let _ = update(
                &mut s,
                Message::Audio(audio::Event::Frame(Analysis {
                    formants: Some([1.0, 2.0, 3.0]),
                    ..Analysis::default()
                })),
            );
        }
        assert_eq!(s.formant_trail.len(), FORMANT_TRAIL_LEN);
    }

    #[test]
    fn initial_state_is_silent_not_full_scale() {
        let s = State::default();
        assert_eq!(s.latest.level_db, crate::dsp::level::FLOOR_DB);
        assert!(s.latest.pitch_hz.is_none());
    }

    #[test]
    fn config_loaded_restores_saved_device_and_enables_capture() {
        let mut s = State::default();
        assert!(!s.config_loaded);
        let cfg = Config {
            input_device: Some("usb-mic".into()),
            ..Config::default()
        };
        let _ = update(&mut s, Message::ConfigLoaded(cfg, None));
        assert!(s.config_loaded);
        assert_eq!(s.input_device.as_deref(), Some("usb-mic"));
        assert_eq!(s.to_config().input_device.as_deref(), Some("usb-mic"));
    }

    #[test]
    fn selecting_a_device_restarts_capture_and_clears_stale_readouts() {
        let mut s = State::default();
        let _ = update(
            &mut s,
            Message::Audio(audio::Event::Started {
                device: "old".into(),
                sample_rate: 48_000,
            }),
        );
        settle(&mut s, Some(200.0));
        let pick = DeviceChoice {
            id: Some("usb-mic".into()),
            label: "USB Mic".into(),
        };
        let _ = update(&mut s, Message::DeviceSelected(pick));
        assert_eq!(s.input_device.as_deref(), Some("usb-mic"));
        assert_eq!(s.status, Status::Starting);
        assert_eq!(s.latest.pitch_hz, None);
        // Back to the system default.
        let _ = update(
            &mut s,
            Message::DeviceSelected(DeviceChoice {
                id: None,
                label: "System default".into(),
            }),
        );
        assert_eq!(s.input_device, None);
    }

    #[test]
    fn device_list_and_notice_events() {
        let mut s = State::default();
        let d = InputDevice {
            id: "a".into(),
            name: "Mic A".into(),
        };
        let _ = update(&mut s, Message::DevicesLoaded(vec![d.clone()]));
        assert_eq!(s.devices, vec![d]);
        let _ = update(
            &mut s,
            Message::Audio(audio::Event::Notice("fell back".into())),
        );
        assert_eq!(s.notice.as_deref(), Some("fell back"));
    }

    #[test]
    fn overview_histories_hold_brightness_only_for_voiced_frames() {
        let mut s = State::default();
        let voiced = Message::Audio(audio::Event::Frame(Analysis {
            pitch_hz: Some(200.0),
            centroid_hz: Some(1200.0),
            level_db: -20.0,
            ..Analysis::default()
        }));
        let _ = update(&mut s, voiced);
        let _ = update(&mut s, frame(None));
        assert!(s.brightness_history[0].is_some());
        assert_eq!(s.brightness_history[1], None);
        assert_eq!(s.level_history[0], -20.0);
    }

    #[test]
    fn theme_selection_applies_and_loads_from_config() {
        let mut s = State::default();
        assert_eq!(s.theme, AppTheme::MaterialDark);
        let _ = update(&mut s, Message::ThemeSelected(AppTheme::OceanLight));
        assert_eq!(s.theme, AppTheme::OceanLight);
        assert_eq!(s.to_config().theme, AppTheme::OceanLight);
        let cfg = Config {
            theme: AppTheme::MaterialLight,
            ..Config::default()
        };
        let _ = update(&mut s, Message::ConfigLoaded(cfg, None));
        assert_eq!(s.theme, AppTheme::MaterialLight);
    }

    #[test]
    fn pitch_format_selection_applies_and_loads_from_config() {
        let mut s = State::default();
        let _ = update(&mut s, Message::PitchFormatSelected(PitchFormat::HzFirst));
        assert_eq!(s.to_config().pitch_format, PitchFormat::HzFirst);
        let _ = update(&mut s, Message::ConfigLoaded(Config::default(), None));
        assert_eq!(s.pitch_format, PitchFormat::NoteFirst);
    }

    #[test]
    fn target_unit_selection_leaves_targets_alone() {
        let mut s = State::default();
        let _ = update(&mut s, Message::TargetUnitSelected(TargetUnit::Note));
        assert_eq!(s.to_config().target_unit, TargetUnit::Note);
        assert_eq!(s.targets, Targets::default());
    }

    #[test]
    fn default_tab_is_the_overview() {
        assert_eq!(State::default().tab, Tab::Overview);
    }

    #[test]
    fn tab_selection() {
        let mut s = State::default();
        let _ = update(&mut s, Message::TabSelected(Tab::Range));
        assert_eq!(s.tab, Tab::Range);
    }

    #[test]
    fn frames_update_range_and_history_with_gaps() {
        let mut s = State::default();
        for hz in [Some(200.0), None, Some(150.0)] {
            settle(&mut s, hz);
        }
        assert_eq!(s.range.min_hz, Some(150.0));
        assert_eq!(s.range.max_hz, Some(200.0));
        // Onset delay, hold, gap, then the new note.
        let (a, b) = (Some(200.0), Some(150.0));
        assert_eq!(
            s.pitch_history,
            vec![None, None, a, a, a, a, a, None, None, None, b, b]
        );
    }

    #[test]
    fn history_is_bounded() {
        let mut s = State::default();
        for _ in 0..HISTORY_LEN + 50 {
            let _ = update(&mut s, frame(Some(200.0)));
        }
        assert_eq!(s.pitch_history.len(), HISTORY_LEN);
        // The three per-frame histories stay aligned for the overview graph.
        assert_eq!(s.brightness_history.len(), HISTORY_LEN);
        assert_eq!(s.level_history.len(), HISTORY_LEN);
    }

    #[test]
    fn toggle_and_reset() {
        let mut s = State::default();
        settle(&mut s, Some(180.0));
        let _ = update(&mut s, Message::ToggleListening);
        assert!(!s.listening);
        assert_eq!(s.status, Status::Stopped);
        // Late frames from a stopped worker are ignored.
        let _ = update(&mut s, frame(Some(500.0)));
        assert_eq!(s.range.max_hz, Some(180.0));
        let _ = update(&mut s, Message::ResetSession);
        assert_eq!(s.range, Range::default());
        assert!(s.pitch_history.is_empty());
    }

    #[test]
    fn started_and_error_events() {
        let mut s = State::default();
        let _ = update(
            &mut s,
            Message::Audio(audio::Event::Started {
                device: "mic".into(),
                sample_rate: 48_000,
            }),
        );
        assert_eq!(
            s.status,
            Status::Listening {
                device: "mic".into(),
                sample_rate: 48_000
            }
        );
        let _ = update(&mut s, Message::Audio(audio::Event::Error("boom".into())));
        assert_eq!(s.status, Status::Error("boom".into()));
        assert!(!s.listening);
    }
}
