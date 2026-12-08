//! User settings, stored as versioned JSON in the XDG config dir.

use crate::domain::notes::PitchFormat;
use crate::domain::targets::{TargetUnit, Targets};
use crate::ui::theme::AppTheme;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub targets: Targets,
    /// Saved input device id; `None` = system default.
    pub input_device: Option<String>,
    pub theme: AppTheme,
    pub pitch_format: PitchFormat,
    pub target_unit: TargetUnit,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            targets: Targets::default(),
            input_device: None,
            theme: AppTheme::default(),
            pitch_format: PitchFormat::default(),
            target_unit: TargetUnit::default(),
        }
    }
}

pub fn default_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "voicetools").map(|d| d.config_dir().join("config.json"))
}

/// Missing or corrupt files fall back to defaults; the caller may surface the error.
pub fn load(path: &Path) -> (Config, Option<String>) {
    match fs::read_to_string(path) {
        Ok(s) => match serde_json::from_str(&s) {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!("Bad config, using defaults: {e}")),
            ),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => (Config::default(), None),
        Err(e) => (
            Config::default(),
            Some(format!("Could not read config: {e}")),
        ),
    }
}

/// Atomic: write a temp file, then rename.
pub fn save(path: &Path, cfg: &Config) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(cfg).map_err(io::Error::other)?,
    )?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("voicetools-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn roundtrip_and_missing_and_corrupt() {
        let dir = temp("cfg");
        let p = dir.join("config.json");
        assert_eq!(load(&p), (Config::default(), None));

        let mut c = Config::default();
        c.targets.pitch_hz = (180.0, 240.0);
        c.input_device = Some("alsa_input.usb-mic".into());
        c.theme = AppTheme::OceanLight;
        c.pitch_format = PitchFormat::HzFirst;
        c.target_unit = TargetUnit::Note;
        save(&p, &c).unwrap();
        assert_eq!(load(&p), (c, None));

        fs::write(&p, "{ not json").unwrap();
        let (c, err) = load(&p);
        assert_eq!(c, Config::default());
        assert!(err.is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn config_from_before_input_device_existed_still_loads() {
        let dir = temp("old");
        let p = dir.join("config.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&p, r#"{"version":1,"targets":{"pitch_hz":[150.0,200.0]}}"#).unwrap();
        let (c, err) = load(&p);
        assert_eq!(err, None);
        assert_eq!(c.input_device, None);
        assert_eq!(c.theme, AppTheme::default());
        assert_eq!(c.pitch_format, PitchFormat::default());
        assert_eq!(c.target_unit, TargetUnit::default());
        assert_eq!(c.targets.pitch_hz, (150.0, 200.0));
        let _ = fs::remove_dir_all(dir);
    }
}
