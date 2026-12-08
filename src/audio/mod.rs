//! Microphone capture. The cpal callback only copies samples into a lock-free ring buffer;
//! a worker thread drains it, runs DSP, and forwards results to iced as `Event`s.

use crate::dsp::Analysis;
use iced::{
    Subscription,
    futures::{SinkExt, StreamExt, channel::mpsc},
};

/// An input device as listed by the host. `id` is the stable string saved in the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
}

/// One row of the device picker. `id: None` means "use the system default".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceChoice {
    pub id: Option<String>,
    pub label: String,
}

impl std::fmt::Display for DeviceChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Picker options: the default first, then each device. A saved device that is no longer
/// present is kept as an explicit "(not found)" row so the selection stays truthful.
pub fn choices(devices: &[InputDevice], selected: Option<&str>) -> Vec<DeviceChoice> {
    let mut out = vec![DeviceChoice {
        id: None,
        label: "System default".into(),
    }];
    out.extend(devices.iter().map(|d| DeviceChoice {
        id: Some(d.id.clone()),
        label: d.name.clone(),
    }));
    if let Some(id) = selected
        && !devices.iter().any(|d| d.id == id)
    {
        out.push(DeviceChoice {
            id: Some(id.to_string()),
            label: format!("{id} (not found)"),
        });
    }
    out
}

/// The row matching the saved selection (see `choices`).
pub fn selected_choice(options: &[DeviceChoice], selected: Option<&str>) -> Option<DeviceChoice> {
    options
        .iter()
        .find(|c| c.id.as_deref() == selected)
        .cloned()
}

#[derive(Debug, Clone)]
pub enum Event {
    /// Non-fatal: e.g. the saved device is missing so the default is used.
    Notice(String),
    Started {
        device: String,
        sample_rate: u32,
    },
    Frame(Analysis),
    Error(String),
}

/// Lists input devices (blocking; call from a `Task`). Empty without the `audio` feature.
pub fn list_input_devices() -> Vec<InputDevice> {
    worker::list_input_devices()
}

/// Runs while subscribed; dropping the subscription stops the worker and the mic.
/// `device` is part of the subscription identity, so changing it restarts capture.
pub fn subscription(device: Option<String>) -> Subscription<Event> {
    Subscription::run_with(device, |device| {
        let device = device.clone();
        iced::stream::channel(64, async move |mut out: mpsc::Sender<Event>| {
            let (tx, mut rx) = mpsc::channel::<Event>(64);
            std::thread::spawn(move || worker::run(tx, device));
            while let Some(ev) = rx.next().await {
                if out.send(ev).await.is_err() {
                    break;
                }
            }
            std::future::pending::<()>().await;
        })
    })
}

#[cfg(feature = "audio")]
mod worker {
    use super::{Event, InputDevice};
    use crate::dsp::{self, pitch::PitchConfig};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BufferSize, ErrorKind, SampleFormat, SizedSample};
    use iced::futures::channel::mpsc::Sender;
    use ringbuf::{
        HeapRb,
        traits::{Consumer, Producer, Split},
    };
    use std::time::Duration;

    fn input_stream<T: SizedSample + Copy + Send + 'static>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mut prod: ringbuf::HeapProd<f32>,
        to_f32: fn(T) -> f32,
        mut err_tx: Sender<Event>,
    ) -> Result<cpal::Stream, cpal::Error> {
        let channels = config.channels as usize;
        device.build_input_stream(
            config,
            // Real-time callback: no allocation, locks or logging. Channel 0 only.
            move |data: &[T], _| {
                for frame in data.chunks(channels) {
                    let _ = prod.try_push(to_f32(frame[0]));
                }
            },
            move |e| {
                // cpal recovers from these by itself; anything else ends the session.
                if !matches!(
                    e.kind(),
                    ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
                ) {
                    let _ = err_tx.try_send(Event::Error(e.to_string()));
                }
            },
            None,
        )
    }

    pub fn list_input_devices() -> Vec<InputDevice> {
        let Ok(devices) = cpal::default_host().input_devices() else {
            return Vec::new();
        };
        devices
            .filter_map(|d| {
                Some(InputDevice {
                    id: d.id().ok()?.to_string(),
                    name: d.to_string(),
                })
            })
            .collect()
    }

    pub fn run(mut tx: Sender<Event>, wanted: Option<String>) {
        if let Err(msg) = run_inner(&mut tx, wanted) {
            let _ = tx.try_send(Event::Error(msg));
        }
    }

    fn run_inner(tx: &mut Sender<Event>, wanted: Option<String>) -> Result<(), String> {
        let host = cpal::default_host();
        let by_id = wanted
            .as_deref()
            .and_then(|s| s.parse::<cpal::DeviceId>().ok())
            .and_then(|id| host.device_by_id(&id));
        if wanted.is_some() && by_id.is_none() {
            let _ = tx.try_send(Event::Notice(format!(
                "Saved input device not found; using the system default ({})",
                wanted.as_deref().unwrap_or_default()
            )));
        }
        let device = by_id
            .or_else(|| host.default_input_device())
            .ok_or("No input device found")?;
        let supported = device.default_input_config().map_err(|e| e.to_string())?;
        let sample_rate = supported.sample_rate();
        let format = supported.sample_format();
        let mut config: cpal::StreamConfig = supported.into();

        let open = |config: cpal::StreamConfig| {
            let (prod, cons) = HeapRb::<f32>::new(sample_rate as usize).split(); // 1 s
            let tx = tx.clone();
            match format {
                SampleFormat::F32 => input_stream::<f32>(&device, config, prod, |s| s, tx),
                SampleFormat::I16 => {
                    input_stream::<i16>(&device, config, prod, |s| s as f32 / 32768.0, tx)
                }
                other => return Err(format!("Unsupported sample format: {other}")),
            }
            .map(|stream| (stream, cons))
            .map_err(|e| e.to_string())
        };
        // One hop per callback keeps frames evenly spaced; not every device allows it.
        config.buffer_size = BufferSize::Fixed(dsp::HOP as u32);
        let (stream, mut cons) = open(config).or_else(|_| {
            config.buffer_size = BufferSize::Default;
            open(config)
        })?;
        stream.play().map_err(|e| e.to_string())?;

        tx.try_send(Event::Started {
            device: device.to_string(),
            sample_rate,
        })
        .map_err(|e| e.to_string())?;

        let cfg = PitchConfig::default();
        let mut framer = dsp::Framer::default();
        let mut scratch = [0.0f32; 1024];
        loop {
            let n = cons.pop_slice(&mut scratch);
            let mut disconnected = false;
            framer.push(&scratch[..n], |window| {
                let a = dsp::analyze(window, sample_rate as f32, &cfg);
                // Full channel: drop the frame rather than lag behind.
                disconnected |=
                    matches!(tx.try_send(Event::Frame(a)), Err(e) if e.is_disconnected());
            });
            if disconnected {
                return Ok(()); // UI stopped listening
            }
            if n == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

#[cfg(not(feature = "audio"))]
mod worker {
    use super::{Event, InputDevice};
    use iced::futures::channel::mpsc::Sender;

    pub fn list_input_devices() -> Vec<InputDevice> {
        Vec::new()
    }

    /// Without audio support this either reports an error or, with `VOICETOOLS_DEMO=1`,
    /// streams synthetic frames so the UI can be exercised on machines without ALSA.
    pub fn run(mut tx: Sender<Event>, _device: Option<String>) {
        if std::env::var_os("VOICETOOLS_DEMO").is_none() {
            let _ = tx.try_send(Event::Error("Built without the `audio` feature".into()));
            return;
        }
        let _ = tx.try_send(Event::Started {
            device: "Demo signal".into(),
            sample_rate: 48_000,
        });
        let mut t = 0.0f32;
        loop {
            t += 1.0 / 94.0;
            let voiced = (t * 0.6).sin() > -0.55;
            let a = crate::dsp::Analysis {
                pitch_hz: voiced.then(|| 200.0 + 45.0 * (t * 0.9).sin() + 8.0 * (t * 7.0).sin()),
                confidence: 0.9,
                rms: 0.1,
                level_db: -30.0 + 14.0 * (t * 1.7).sin() - if voiced { 0.0 } else { 40.0 },
                formants: voiced.then(|| {
                    [
                        650.0 + 80.0 * (t * 0.5).sin(),
                        1500.0 + 300.0 * (t * 0.4).cos(),
                        2700.0,
                    ]
                }),
                centroid_hz: voiced.then(|| 1100.0 + 500.0 * (t * 0.35).sin()),
            };
            if matches!(tx.try_send(Event::Frame(a)), Err(e) if e.is_disconnected()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(11));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str) -> InputDevice {
        InputDevice {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn choices_start_with_default_and_list_devices() {
        let c = choices(&[dev("a", "Mic A"), dev("b", "Mic B")], None);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].id, None);
        assert_eq!(selected_choice(&c, None).unwrap().label, "System default");
        assert_eq!(selected_choice(&c, Some("b")).unwrap().label, "Mic B");
    }

    #[test]
    fn missing_saved_device_is_shown_not_hidden() {
        let c = choices(&[dev("a", "Mic A")], Some("gone"));
        let sel = selected_choice(&c, Some("gone")).unwrap();
        assert!(sel.label.contains("not found"));
        assert_eq!(sel.id.as_deref(), Some("gone"));
    }
}
