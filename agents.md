# agents.md — VoiceTools

Guidance for AI coding agents (and humans) working on this repo.

## Project summary

VoiceTools is a small, visual, real-time **voice training tool** written in Rust using **iced** and **The Elm Architecture (TEA)**. It listens to the microphone and shows feedback useful for voice feminization training:

- **Pitch (F0)**: current note and Hz, scrolling pitch-over-time graph.
- **Pitch range**: session min/max, sustained low/high notes, range display.
- **Volume**: relative loudness meter (dBFS, not calibrated SPL).
- **Resonance**: F1/F2/F3 formant numbers, F1/F2 vowel-space plot, spectrogram with LPC envelope, and a single simplified "brightness" score.
- **Session stats** saved locally so progress can be seen over time.

Platform: **Linux only** (ALSA/PipeWire/JACK via cpal). Don't add cross-platform code paths unless asked.

Default presets target **feminization (MtF/transfem)** training. Targets are user-editable in settings. Don't hardcode them in logic.

## Tech stack

| Concern | Choice |
|---|---|
| GUI | `iced` (Elm-style: State, Message, update, view, subscription) |
| Audio input | `cpal` + lock-free ring buffer (e.g. `ringbuf`) |
| FFT | `rustfft` |
| Pitch detection | YIN / pYIN-style, implemented in-repo (`dsp/pitch.rs`) |
| Formants | LPC (autocorrelation + Levinson-Durbin) + root finding, in-repo |
| Persistence | `serde` + JSON (config and session stats) in XDG dirs (`directories` crate) |
| Tests | built-in `#[test]`, synthetic signals; `criterion` for benches |

Dependency policy: **pragmatic**. Well-known, maintained crates are fine. Don't add a crate for something that's about 20 lines of code. Mention new dependencies in your summary.

## Architecture (TEA)

```
 mic ─► cpal callback ─► ring buffer ─► Subscription (tick) ─► Message::AudioFrame(Analysis)
                                                                       │
                       view(&State) ◄──── State ◄──── update(State, Message) ─┘
```

Rules:

1. **`State`** is plain data. It holds no handles to threads, devices or GUI widgets, other than what iced requires.
2. **`Message`** is an enum of everything that can happen (user input, audio frame, timer tick, settings change, load/save result).
3. **`update(&mut State, Message) -> Task<Message>`** is the only place state changes. It's **pure aside from the returned Task**. No I/O, no sleeping, no locking inside it.
4. **`view(&State) -> Element<Message>`** is a pure function of state. No mutation, no DSP in view code.
5. **Side effects** (audio device, file I/O) live behind `Task`s and `Subscription`s.
6. **DSP is pure functions**: `&[f32] -> Analysis`. It has no knowledge of iced, cpal or State. The only link is the subscription that calls it and wraps the result in a Message.

### Audio and real-time rules

- The cpal callback **only** copies samples into the ring buffer. No allocation, no locks, no logging, no DSP.
- Analysis runs outside the callback, in the subscription/worker, on a fixed window with hop (start with 2048 samples at the device rate, hop 512, and tune with benches).
- Never block the UI thread. Dropping frames is OK. Lagging behind is not.
- Handle device errors, missing mic and sample-rate changes as Messages that show in the UI. Never `unwrap()` on device operations.

## Build notes

- Crate is a lib (`src/lib.rs`) plus a thin `main.rs`, so tests and benches can reach everything.
- cpal needs ALSA dev headers (`alsa-lib` devel package; `alsa.pc` must be visible to pkg-config). Without them, use `--no-default-features` (disables the `audio` feature; the worker then just reports an error). CI-style check: `cargo clippy --no-default-features --all-targets -- -D warnings && cargo test --no-default-features`.
- Edition 2024. The audio worker thread (ring buffer drain + DSP) lives in `audio/mod.rs`, bridged to iced via `Subscription::run`. It only runs while `State.listening` is true.

## Planned layout

```
src/
  main.rs            // iced::application wiring only
  app.rs             // State, Message, update, view dispatch, subscription
  audio/
    mod.rs           // cpal stream setup, ring buffer, device listing
  dsp/
    mod.rs           // Analysis struct, analyze(window, sample_rate)
    pitch.rs         // YIN/pYIN F0 + voicing confidence
    formants.rs      // LPC, Levinson-Durbin, root finding -> F1..F3
    spectrum.rs      // windowing, FFT, spectrogram column
    level.rs         // RMS / dBFS
    smoothing.rs     // median/EMA filters, PitchTracker (onset/jump rejection, short-gap hold)
  domain/
    notes.rs         // Hz <-> MIDI <-> note name, cents
    range.rs         // session range tracking (min/max/sustained)
    targets.rs       // target zones (pitch, F1/F2, brightness) + presets
    brightness.rs    // simplified resonance score
  ui/
    tabs/{pitch,resonance,range,settings}.rs
    widgets/         // canvas-based plots: pitch_graph, vowel_space, spectrogram, meter
    theme.rs
  storage/
    config.rs        // user settings
    sessions.rs      // per-session stats
benches/dsp.rs
tests/               // integration tests with synthetic audio
```

Keep this structure unless there's a reason. If you change it, update this file.

## UI spec (v1: tabbed views)

- **Overview tab (default, for practice)**: four stat cards (pitch, resonance, volume, session range) above one combined graph. The graph has pitch as a solid line on a log Hz axis with the target band, brightness as a dashed line on a 0-100 right axis, and volume as a soft area along the bottom, all on one scrolling time axis (`ui/widgets/overview_graph.rs`, about 10 s of history). Per-frame histories (`pitch_history`, `brightness_history`, `level_history`) stay the same length.
- **Design**: Material 3-style. Tonal cards, pill buttons, underlined tabs, 4 dp spacing, shape and type scales all live in `ui/style.rs`. Themes (`ui/theme.rs`: Material Dark/Light, Ocean Dark/Light) are iced palettes built from M3 baseline colours and are saved in the config. New widgets should take colours from the theme, never hard-code them.
- **Demo mode**: when built without `audio`, `VOICETOOLS_DEMO=1` streams synthetic frames so the UI can be exercised on machines without ALSA.

- **Pitch tab**: big current note and Hz, cents offset, scrolling pitch graph with target band, and a volume meter.
- **Resonance tab**: F1/F2/F3 numbers, F1/F2 vowel-space plot (trail plus target zone), spectrogram with LPC envelope overlay, and a brightness score.
- **Range tab**: session low/high, a piano-roll-style range bar, and history from saved sessions.
- **Settings tab**: input device, target presets and custom targets (set by Hz or by note, always stored in Hz), pitch display order ("Note (Hz)" or "Hz (Note)", applied to all pitch readouts; graph axes stay in Hz), smoothing strength, analysis window, and theme.
- A persistent footer or header shows mic status, session timer, and start/stop/reset.
- Plots are drawn with iced `canvas`. Unvoiced or silent frames **must show as gaps**, not as zero or stale values. The one exception: `PitchTracker` holds the last pitch over dropouts of ~30 ms or less.

## DSP notes and pitfalls

- **Pitch**: YIN with a voicing-confidence output. Reject frames below a threshold. Guard against octave jumps with temporal smoothing (median filter plus a max-jump rule). Pitch search range should come from config (default roughly 60–1000 Hz).
- **Formants**: pre-emphasize, window, downsample to about 10–12 kHz, LPC order about `2 + sr/1000`, pick roots by frequency and bandwidth. Formants are **noisy and only meaningful on voiced, vowel-like frames**. Gate on voicing and level, and smooth. Show "no data" instead of garbage.
- **Brightness score**: a documented, deterministic mapping (e.g. from F2/F3 and spectral centroid) to 0–100. State the formula in code comments. It's a **guide, not a clinical measure**.
- **Volume**: relative dBFS. Label it as such. Don't claim SPL.
- Sample rate comes from the device. Don't assume 44.1 or 48 kHz.
- Avoid allocation in hot DSP paths: reuse buffers and FFT plans.

## Persistence and privacy

- Local only. **No network access, no telemetry, no audio recording** in v1. Only derived stats are stored (per-session min/max/mean pitch, formant summaries, duration, timestamp).
- Files go in XDG config/data dirs. Use versioned JSON (`"version": 1`) and tolerate unknown or missing fields.
- Writes should be atomic (write temp file, then rename). A corrupt file must not crash the app: fall back to defaults and surface a message.

## Testing and quality bar

All of these are required before considering work done:

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- **DSP unit tests with synthetic signals**: sine and harmonic stacks at known F0 (including low and high edges), noise/silence (must be unvoiced), and synthetic vowel-like signals (impulse train through formant filters) with known F1/F2 within tolerance.
- **Pure `update()` tests**: feed Message sequences into State and assert on the result. No GUI or audio device is needed. Each new Message variant gets at least one test.
- **Benchmarks** (`cargo bench`, criterion): per-window analysis must stay well under the hop duration (target under 25% of it). Record regressions in the PR/summary.
- Domain logic (note conversion, range tracking, target zones) is pure and should be unit-tested.

## Conventions

- Rust 2021+ (or latest stable edition), stable toolchain only.
- No `unwrap()`/`expect()` outside tests and clearly infallible cases. Use `thiserror` or plain enums for errors.
- No `unsafe` unless unavoidable. Explain why in a comment.
- Prefer small modules and plain functions over trait-heavy abstractions.
- Comments explain *why* (especially DSP choices and constants). Name magic numbers.
- Keep commits focused. Don't commit generated files or user data.

## Agent workflow

1. Read this file and the relevant module before changing anything.
2. For DSP changes, **write or update the synthetic-signal test first**.
3. Keep `update()` pure and `view()` pure. If you feel the need to break that, add a Message and a Task instead.
4. Run fmt, clippy and tests before finishing. Say which ones you ran and what failed, if anything.
5. Don't make big structural, dependency or UI-scope changes without asking.
6. Update this file when decisions change.

## Out of scope (v1)

Audio recording/playback, cloud sync, accounts, Windows/macOS/web builds, masculinization presets (config supports custom targets, so this can come later), real-time voice effects or pitch shifting, and medical or clinical claims.

## Open questions / to decide later

- Exact default feminization target zones (pitch band, F1/F2 region, brightness range). Source them from published voice-training guidance and keep them editable.
- Whether to upgrade YIN to full pYIN (HMM tracking) if octave errors persist.
- Whether the analysis should move to a dedicated thread if benches show it getting tight.
- Spectrogram frequency scale (linear vs mel) and color map.
- Formant accuracy at higher f0: LPC snaps to harmonics, so F1 can be off by up to ~f0/2 (tested up to 180 Hz). At about 220 Hz, spurious poles can appear (e.g. /e/ gave F2 ~ 794 Hz). Consider smoothing across frames, pitch-adaptive LPC order, or a harmonic-aware method. This matters for feminization targets.
