use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub interval_secs: u64,
    pub signal_db: i32,
    pub freq_hz: f32,
    pub duration_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_secs: 60,
            signal_db: -60,
            freq_hz: 35.0,
            duration_ms: 200,
        }
    }
}

impl Config {
    /// Linear amplitude corresponding to `signal_db` (0 dBFS = 1.0).
    pub fn amplitude(&self) -> f32 {
        10.0_f32.powf(self.signal_db as f32 / 20.0)
    }

    pub fn parse(input: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in input.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "enabled" => {
                    if let Ok(v) = value.parse::<bool>() {
                        cfg.enabled = v;
                    }
                }
                "interval_secs" => {
                    if let Ok(v) = value.parse::<u64>() {
                        cfg.interval_secs = v.clamp(5, 3600);
                    }
                }
                "signal_db" => {
                    if let Ok(v) = value.parse::<i32>() {
                        cfg.signal_db = v.clamp(-80, -12);
                    }
                }
                "freq_hz" => {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            cfg.freq_hz = v.clamp(20.0, 200.0);
                        }
                    }
                }
                "duration_ms" => {
                    if let Ok(v) = value.parse::<u64>() {
                        cfg.duration_ms = v.clamp(50, 1000);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        format!(
            "enabled={}\ninterval_secs={}\nsignal_db={}\nfreq_hz={}\nduration_ms={}\n",
            self.enabled, self.interval_secs, self.signal_db, self.freq_hz, self.duration_ms
        )
    }

    pub fn config_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        let base = std::env::var_os("APPDATA").map(PathBuf::from);

        #[cfg(target_os = "macos")]
        let base = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"));

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));

        base.map(|dir| dir.join("audio-caffein").join("config.ini"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(path) {
            Ok(contents) => Self::parse(&contents),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = Config::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.interval_secs, 60);
        assert_eq!(cfg.signal_db, -60);
        assert_eq!(cfg.freq_hz, 35.0);
        assert_eq!(cfg.duration_ms, 200);
    }

    #[test]
    fn round_trip_serialize_parse() {
        let cfg = Config {
            enabled: false,
            interval_secs: 120,
            signal_db: -48,
            freq_hz: 45.5,
            duration_ms: 300,
        };
        let serialized = cfg.serialize();
        assert_eq!(Config::parse(&serialized), cfg);
    }

    #[test]
    fn invalid_and_out_of_range_values_fall_back_or_clamp() {
        let input = "\
# comment
; semicolon comment
enabled=notabool
interval_secs=1
signal_db=5
freq_hz=NaN
duration_ms=99999
unknown_key=123
";
        let cfg = Config::parse(input);
        assert!(cfg.enabled);
        assert_eq!(cfg.interval_secs, 5);
        assert_eq!(cfg.signal_db, -12);
        assert_eq!(cfg.freq_hz, 35.0);
        assert_eq!(cfg.duration_ms, 1000);
    }

    #[test]
    fn db_to_amplitude_conversion() {
        let cfg = Config {
            signal_db: -60,
            ..Config::default()
        };
        assert!((cfg.amplitude() - 0.001).abs() < 1e-6);

        let cfg2 = Config {
            signal_db: -20,
            ..Config::default()
        };
        assert!((cfg2.amplitude() - 0.1).abs() < 1e-6);
    }
}
