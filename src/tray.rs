use tray_icon::menu::{
    CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{TrayIcon, TrayIconBuilder};

use crate::config::Config;
use crate::icon;

const INTERVAL_OPTIONS: &[(u64, &str)] = &[
    (30, "30s"),
    (60, "60s (Default)"),
    (120, "2m"),
    (300, "5m"),
    (600, "10m"),
];

const SIGNAL_OPTIONS: &[(i32, &str)] = &[
    (-60, "Subtle (-60 dB)"),
    (-48, "Low (-48 dB)"),
    (-36, "Medium (-36 dB)"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleEnabled,
    PingNow,
    AudibleTest,
    SetInterval(u64),
    SetSignalDb(i32),
    Quit,
}

pub struct TrayController {
    tray_icon: TrayIcon,
    status_item: MenuItem,
    device_item: MenuItem,
    toggle_item: MenuItem,
    ping_now_item: MenuItem,
    audible_test_item: MenuItem,
    quit_item: MenuItem,
    interval_items: Vec<(u64, CheckMenuItem)>,
    signal_items: Vec<(i32, CheckMenuItem)>,
}

impl TrayController {
    pub fn new(config: &Config) -> Result<Self, String> {
        let menu = Menu::new();

        let status_item = MenuItem::new(format_status(config), false, None);
        let device_item = MenuItem::new("Device: Waiting...", false, None);
        let toggle_item = MenuItem::new(toggle_label(config.enabled), true, None);
        let ping_now_item = MenuItem::new("Ping Now", true, None);
        let audible_test_item = MenuItem::new("Test Sound (Audible)", true, None);
        let quit_item = MenuItem::new("Quit", true, None);

        let interval_submenu = Submenu::new("Interval", true);
        let mut interval_items = Vec::with_capacity(INTERVAL_OPTIONS.len());
        for &(secs, label) in INTERVAL_OPTIONS {
            let item = CheckMenuItem::new(label, true, config.interval_secs == secs, None);
            interval_submenu
                .append(&item)
                .map_err(|e| format!("Failed to add interval item: {e}"))?;
            interval_items.push((secs, item));
        }

        let signal_submenu = Submenu::new("Signal Level", true);
        let mut signal_items = Vec::with_capacity(SIGNAL_OPTIONS.len());
        for &(db, label) in SIGNAL_OPTIONS {
            let item = CheckMenuItem::new(label, true, config.signal_db == db, None);
            signal_submenu
                .append(&item)
                .map_err(|e| format!("Failed to add signal item: {e}"))?;
            signal_items.push((db, item));
        }

        menu.append_items(&[
            &status_item,
            &device_item,
            &PredefinedMenuItem::separator(),
            &toggle_item,
            &ping_now_item,
            &audible_test_item,
            &interval_submenu,
            &signal_submenu,
            &PredefinedMenuItem::separator(),
            &quit_item,
        ])
        .map_err(|e| format!("Failed to build tray menu: {e}"))?;

        let initial_icon = if config.enabled {
            icon::active_icon()
        } else {
            icon::paused_icon()
        };

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(format_tooltip(config, None))
            .with_icon(initial_icon)
            .build()
            .map_err(|e| format!("Failed to create tray icon: {e}"))?;

        Ok(Self {
            tray_icon,
            status_item,
            device_item,
            toggle_item,
            ping_now_item,
            audible_test_item,
            quit_item,
            interval_items,
            signal_items,
        })
    }

    pub fn sync_config(&self, config: &Config, last_device: Option<&str>) {
        self.status_item.set_text(format_status(config));
        self.toggle_item.set_text(toggle_label(config.enabled));

        for (secs, item) in &self.interval_items {
            item.set_checked(*secs == config.interval_secs);
        }
        for (db, item) in &self.signal_items {
            item.set_checked(*db == config.signal_db);
        }

        let icon = if config.enabled {
            icon::active_icon()
        } else {
            icon::paused_icon()
        };
        let _ = self.tray_icon.set_icon(Some(icon));
        let _ = self
            .tray_icon
            .set_tooltip(Some(format_tooltip(config, last_device)));
    }

    pub fn set_last_ping_ok(&self, config: &Config, device: &str) {
        let short = truncate_label(device, 42);
        self.device_item.set_text(format!("Device: {short}"));
        let _ = self
            .tray_icon
            .set_tooltip(Some(format_tooltip(config, Some(&short))));
    }

    pub fn set_last_ping_err(&self, config: &Config, error: &str) {
        let short = truncate_label(error, 42);
        self.device_item.set_text(format!("Device: {short}"));
        let _ = self
            .tray_icon
            .set_tooltip(Some(format_tooltip(config, Some(&short))));
    }

    pub fn handle_menu_event(&self, id: &MenuId) -> Option<TrayAction> {
        if id == self.toggle_item.id() {
            return Some(TrayAction::ToggleEnabled);
        }
        if id == self.ping_now_item.id() {
            return Some(TrayAction::PingNow);
        }
        if id == self.audible_test_item.id() {
            return Some(TrayAction::AudibleTest);
        }
        if id == self.quit_item.id() {
            return Some(TrayAction::Quit);
        }
        for (secs, item) in &self.interval_items {
            if id == item.id() {
                return Some(TrayAction::SetInterval(*secs));
            }
        }
        for (db, item) in &self.signal_items {
            if id == item.id() {
                return Some(TrayAction::SetSignalDb(*db));
            }
        }
        None
    }
}

fn toggle_label(enabled: bool) -> &'static str {
    if enabled {
        "Pause"
    } else {
        "Resume"
    }
}

fn format_interval(secs: u64) -> String {
    if secs >= 60 && secs % 60 == 0 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

fn format_status(config: &Config) -> String {
    if config.enabled {
        format!(
            "Status: Active (every {}, {} dB)",
            format_interval(config.interval_secs),
            config.signal_db
        )
    } else {
        "Status: Paused".to_string()
    }
}

fn format_tooltip(config: &Config, device: Option<&str>) -> String {
    let state = if config.enabled {
        format!("Active ({})", format_interval(config.interval_secs))
    } else {
        "Paused".to_string()
    };
    match device {
        Some(dev) => format!("Audio Caffein — {state}\n{dev}"),
        None => format!("Audio Caffein — {state}"),
    }
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{prefix}...")
}
