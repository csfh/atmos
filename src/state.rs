use rune::TextEdit;
use serde::{Deserialize, Serialize};

use crate::metrics::Feed;

/// Sidebar navigation clusters matching Atmos `CONTEXT.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavGroup {
    Overview,
    Look,
    Input,
    Device,
    Apps,
    Admin,
}

impl NavGroup {
    pub const ALL: &'static [NavGroup] = &[
        NavGroup::Overview,
        NavGroup::Look,
        NavGroup::Input,
        NavGroup::Device,
        NavGroup::Apps,
        NavGroup::Admin,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NavGroup::Overview => "Overview",
            NavGroup::Look => "Look",
            NavGroup::Input => "Input",
            NavGroup::Device => "Device",
            NavGroup::Apps => "Apps",
            NavGroup::Admin => "Admin",
        }
    }
}

/// Every hub listed in Atmos README.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Hub {
    // Overview
    Home,
    Monitor,
    Sentinel,
    Favorites,
    // Look
    Appearance,
    Displays,
    Windows,
    Workspaces,
    Bar,
    Notifications,
    Profiles,
    // Input
    Input,
    Keybindings,
    Accessibility,
    // Device
    Sound,
    Capture,
    Hardware,
    Drivers,
    Disks,
    Network,
    Bluetooth,
    Power,
    Idle,
    // Apps
    Defaults,
    Agentic,
    Applications,
    Software,
    Hooks,
    // Admin
    System,
    Tweaks,
    Omafile,
    Accounts,
    Security,
    Services,
}

impl Hub {
    pub const ALL: &'static [Hub] = &[
        // Overview
        Hub::Home,
        Hub::Monitor,
        Hub::Sentinel,
        Hub::Favorites,
        // Look
        Hub::Appearance,
        Hub::Displays,
        Hub::Windows,
        Hub::Workspaces,
        Hub::Bar,
        Hub::Notifications,
        Hub::Profiles,
        // Input
        Hub::Input,
        Hub::Keybindings,
        Hub::Accessibility,
        // Device
        Hub::Sound,
        Hub::Capture,
        Hub::Hardware,
        Hub::Drivers,
        Hub::Disks,
        Hub::Network,
        Hub::Bluetooth,
        Hub::Power,
        Hub::Idle,
        // Apps
        Hub::Defaults,
        Hub::Agentic,
        Hub::Applications,
        Hub::Software,
        Hub::Hooks,
        // Admin
        Hub::System,
        Hub::Tweaks,
        Hub::Omafile,
        Hub::Accounts,
        Hub::Security,
        Hub::Services,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Hub::Home => "home",
            Hub::Monitor => "monitor",
            Hub::Sentinel => "sentinel",
            Hub::Favorites => "favorites",
            Hub::Appearance => "appearance",
            Hub::Displays => "displays",
            Hub::Windows => "windows",
            Hub::Workspaces => "workspaces",
            Hub::Bar => "bar",
            Hub::Notifications => "notifications",
            Hub::Profiles => "profiles",
            Hub::Input => "input",
            Hub::Keybindings => "keybindings",
            Hub::Accessibility => "accessibility",
            Hub::Sound => "sound",
            Hub::Capture => "capture",
            Hub::Hardware => "hardware",
            Hub::Drivers => "drivers",
            Hub::Disks => "disks",
            Hub::Network => "network",
            Hub::Bluetooth => "bluetooth",
            Hub::Power => "power",
            Hub::Idle => "idle",
            Hub::Defaults => "defaults",
            Hub::Agentic => "agentic",
            Hub::Applications => "applications",
            Hub::Software => "software",
            Hub::Hooks => "hooks",
            Hub::System => "system",
            Hub::Tweaks => "tweaks",
            Hub::Omafile => "omafile",
            Hub::Accounts => "accounts",
            Hub::Security => "security",
            Hub::Services => "services",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Hub::Home => "Home",
            Hub::Monitor => "Monitor",
            Hub::Sentinel => "Sentinel",
            Hub::Favorites => "Favorites",
            Hub::Appearance => "Appearance",
            Hub::Displays => "Displays",
            Hub::Windows => "Windows",
            Hub::Workspaces => "Workspaces",
            Hub::Bar => "Bar",
            Hub::Notifications => "Notifications",
            Hub::Profiles => "Profiles",
            Hub::Input => "Input",
            Hub::Keybindings => "Keybindings",
            Hub::Accessibility => "Accessibility",
            Hub::Sound => "Sound",
            Hub::Capture => "Capture",
            Hub::Hardware => "Hardware",
            Hub::Drivers => "Drivers",
            Hub::Disks => "Disks",
            Hub::Network => "Network",
            Hub::Bluetooth => "Bluetooth",
            Hub::Power => "Power",
            Hub::Idle => "Idle",
            Hub::Defaults => "Defaults",
            Hub::Agentic => "Agentic",
            Hub::Applications => "Applications",
            Hub::Software => "Software",
            Hub::Hooks => "Hooks",
            Hub::System => "System",
            Hub::Tweaks => "Tweaks",
            Hub::Omafile => "Omafile",
            Hub::Accounts => "Accounts",
            Hub::Security => "Security",
            Hub::Services => "Services",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Hub::Home => "Live machine overview and quick settings",
            Hub::Monitor => "Processor load, memory, and uptime",
            Hub::Sentinel => "Flags heavy processes and open listening ports",
            Hub::Favorites => "Pinned settings you adjust often",
            Hub::Appearance => "Active Omarchy theme, colors, and typography",
            Hub::Displays => "Resolution, refresh rate, scale, and night light",
            Hub::Windows => "Gaps, borders, corners, blur, and tiling layout",
            Hub::Workspaces => "Workspace rules, defaults, and navigation",
            Hub::Bar => "Status bar position, height, and transparency",
            Hub::Notifications => "Banner behavior and Do Not Disturb mode",
            Hub::Profiles => "Switch between saved desktop profiles",
            Hub::Input => "Pointer, touchpad, and keyboard repeat settings",
            Hub::Keybindings => "Hyprland keyboard chords and actions",
            Hub::Accessibility => "Reduced motion, contrast, and readability",
            Hub::Sound => "Output volume, mute, and microphone controls",
            Hub::Capture => "Screenshot and screen recording defaults",
            Hub::Hardware => "Machine, processor, OS, and kernel details",
            Hub::Drivers => "GPU, network, and firmware driver status",
            Hub::Disks => "Storage devices, mounts, and capacity",
            Hub::Network => "Connection status, Wi-Fi, VPN, and DNS",
            Hub::Bluetooth => "Adapter power and paired devices",
            Hub::Power => "Performance, balanced, and power-saver profiles",
            Hub::Idle => "Screen dim, lock, and suspend timers",
            Hub::Defaults => "Default browser, terminal, and editor",
            Hub::Agentic => "Agent MCP server and tool integration",
            Hub::Applications => "Installed desktop apps and launchers",
            Hub::Software => "Packages, updates, and repositories",
            Hub::Hooks => "Scripts run on theme and system events",
            Hub::System => "Updates, diagnostics, and maintenance",
            Hub::Tweaks => "Kernel parameters and system behavior",
            Hub::Omafile => "Export and import settings as Markdown",
            Hub::Accounts => "Local user account and hostname",
            Hub::Security => "Firewall, SSH, and access policies",
            Hub::Services => "Systemd user and host services",
        }
    }

    pub fn group(self) -> NavGroup {
        match self {
            Hub::Home | Hub::Monitor | Hub::Sentinel | Hub::Favorites => NavGroup::Overview,
            Hub::Appearance
            | Hub::Displays
            | Hub::Windows
            | Hub::Workspaces
            | Hub::Bar
            | Hub::Notifications
            | Hub::Profiles => NavGroup::Look,
            Hub::Input | Hub::Keybindings | Hub::Accessibility => NavGroup::Input,
            Hub::Sound
            | Hub::Capture
            | Hub::Hardware
            | Hub::Drivers
            | Hub::Disks
            | Hub::Network
            | Hub::Bluetooth
            | Hub::Power
            | Hub::Idle => NavGroup::Device,
            Hub::Defaults
            | Hub::Agentic
            | Hub::Applications
            | Hub::Software
            | Hub::Hooks => NavGroup::Apps,
            Hub::System
            | Hub::Tweaks
            | Hub::Omafile
            | Hub::Accounts
            | Hub::Security
            | Hub::Services => NavGroup::Admin,
        }
    }

    pub fn from_slug(slug: &str) -> Option<Hub> {
        let lower = slug.trim().to_ascii_lowercase();
        let first = lower.split('/').next().unwrap_or(&lower);
        Hub::ALL.iter().copied().find(|h| h.slug() == first)
    }

    pub fn in_group(group: NavGroup) -> impl Iterator<Item = Hub> {
        Hub::ALL.iter().copied().filter(move |h| h.group() == group)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub dark_mode: bool,
    pub accent_color: String,
    pub gaps_in: i32,
    pub gaps_out: i32,
    pub border_size: i32,
    pub rounding: i32,
    pub blur_enabled: bool,
    pub blur_size: i32,
    pub animations_enabled: bool,
    pub layout: String,
    pub bar_position: String,
    pub bar_height: i32,
    pub bar_transparent: bool,
    pub notifications: bool,
    pub dnd: bool,
    pub font_family: String,
    pub font_size: i32,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub sensitivity: f32,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    pub kb_layout: String,
    pub reduce_motion: bool,
    pub high_contrast: bool,
    pub power_profile: String,
    pub idle_dim_sec: i32,
    pub idle_lock_sec: i32,
    pub idle_suspend_sec: i32,
    pub night_light: bool,
    pub night_light_temp: i32,
    pub volume: i32,
    pub muted: bool,
    pub mic_muted: bool,
    pub wifi_enabled: bool,
    pub bluetooth_enabled: bool,
    pub default_browser: String,
    pub default_terminal: String,
    pub default_editor: String,
    pub auto_update: bool,
    pub firewall_enabled: bool,
    pub ssh_enabled: bool,
    pub hostname: String,
    pub user: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "tokyo-night".into(),
            dark_mode: true,
            accent_color: "blue".into(),
            gaps_in: 6,
            gaps_out: 12,
            border_size: 2,
            rounding: 10,
            blur_enabled: true,
            blur_size: 6,
            animations_enabled: true,
            layout: "dwindle".into(),
            bar_position: "top".into(),
            bar_height: 32,
            bar_transparent: true,
            notifications: true,
            dnd: false,
            font_family: "JetBrains Mono".into(),
            font_size: 11,
            natural_scroll: true,
            tap_to_click: true,
            sensitivity: 0.0,
            repeat_rate: 40,
            repeat_delay: 300,
            kb_layout: "us".into(),
            reduce_motion: false,
            high_contrast: false,
            power_profile: "balanced".into(),
            idle_dim_sec: 180,
            idle_lock_sec: 300,
            idle_suspend_sec: 900,
            night_light: false,
            night_light_temp: 4200,
            volume: 65,
            muted: false,
            mic_muted: false,
            wifi_enabled: true,
            bluetooth_enabled: true,
            default_browser: "chromium".into(),
            default_terminal: "ghostty".into(),
            default_editor: "nvim".into(),
            auto_update: true,
            firewall_enabled: true,
            ssh_enabled: false,
            hostname: "omarchy".into(),
            user: "user".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveMetrics {
    pub cpu_cores: u32,
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    #[serde(alias = "memTotalMB")]
    pub mem_total_mb: u64,
    #[serde(alias = "memUsedMB")]
    pub mem_used_mb: u64,
    #[serde(alias = "memAvailMB")]
    pub mem_avail_mb: u64,
    pub uptime_sec: f64,
    pub sampled_at_ms: i64,
}

impl LiveMetrics {
    pub fn mem_ratio(&self) -> f32 {
        if self.mem_total_mb == 0 {
            return 0.0;
        }
        (self.mem_used_mb as f32 / self.mem_total_mb as f32).clamp(0.0, 1.0)
    }

    pub fn load_ratio(&self) -> f32 {
        if self.cpu_cores == 0 {
            return 0.0;
        }
        (self.load1 as f32 / self.cpu_cores as f32).clamp(0.0, 1.0)
    }

    pub fn uptime_label(&self) -> String {
        let secs = self.uptime_sec as u64;
        let d = secs / 86_400;
        let h = (secs % 86_400) / 3600;
        let m = (secs % 3600) / 60;
        if d > 0 {
            format!("{d}d {h}h")
        } else if h > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{m}m")
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HostInfo {
    pub hostname: String,
    pub os: String,
    pub arch: String,
    pub cpus: u32,
    pub kernel: String,
    pub uptime: f64,
}

impl HostInfo {
    /// `7.3.10-4-omarchy` from the `Linux version 7.3.10-4-omarchy (…)` line atmosd sends.
    pub fn kernel_release(&self) -> &str {
        self.kernel
            .strip_prefix("Linux version ")
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or(&self.kernel)
    }
}

/// How many live samples the window keeps, about two minutes at one every two seconds.
pub const HISTORY_LEN: usize = 60;

/// Load and memory over the last [`HISTORY_LEN`] samples, oldest first. Kept in the window only.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub load: Vec<f32>,
    pub mem: Vec<f32>,
}

pub struct AppState {
    pub active_hub: Hub,
    pub settings: Settings,
    pub live: LiveMetrics,
    /// Metrics pushed by the atmosd service. `live` is still polled, one process per sample.
    pub metrics: Feed,
    pub host: HostInfo,
    pub backend_version: String,
    pub backend_connected: bool,
    pub status_message: Option<String>,
    pub search_query: String,
    /// The sidebar search field. `search_query` follows its text.
    pub search: TextEdit,
    /// Search was opened from the icon rail, so the full sidebar stays until a hub is chosen or
    /// Escape. Focus can't say this: pressing a hub takes it before the release lands.
    pub search_open: bool,
    pub history: History,
    /// The hub whose sidebar row was last scrolled into view.
    pub revealed: Option<Hub>,
    /// When the next live sample is due, on Rune's clock.
    pub next_sample: f64,
    pub show_shortcuts: bool,
    pub favorites: Vec<Hub>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            active_hub: Hub::Home,
            settings: Settings::default(),
            live: LiveMetrics {
                cpu_cores: 8,
                load1: 0.42,
                load5: 0.38,
                load15: 0.31,
                mem_total_mb: 16384,
                mem_used_mb: 6144,
                mem_avail_mb: 10240,
                uptime_sec: 12_480.0,
                sampled_at_ms: 0,
            },
            metrics: Feed::default(),
            host: HostInfo {
                hostname: "omarchy".into(),
                os: "linux".into(),
                arch: "amd64".into(),
                cpus: 8,
                kernel: "Linux".into(),
                uptime: 12_480.0,
            },
            backend_version: "0.4.0-go".into(),
            backend_connected: false,
            status_message: None,
            search_query: String::new(),
            search: TextEdit::new(""),
            search_open: false,
            history: History::default(),
            revealed: None,
            next_sample: 0.0,
            show_shortcuts: false,
            favorites: vec![
                Hub::Appearance,
                Hub::Windows,
                Hub::Input,
                Hub::Network,
                Hub::Power,
                Hub::Defaults,
            ],
        }
    }
}

impl AppState {
    pub fn accent_index(&self) -> usize {
        match self.settings.accent_color.as_str() {
            "blue" => 0,
            "purple" => 1,
            "pink" => 2,
            "red" => 3,
            "orange" => 4,
            "yellow" => 5,
            "green" => 6,
            _ => 0,
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some(msg.into());
    }

    pub fn filtered_hubs(&self) -> Vec<Hub> {
        let q = self.search_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Hub::ALL.to_vec();
        }
        Hub::ALL
            .iter()
            .copied()
            .filter(|h| {
                h.label().to_ascii_lowercase().contains(&q)
                    || h.description().to_ascii_lowercase().contains(&q)
                    || h.group().label().to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn open_search(&mut self) {
        self.search.focused = true;
        self.search_open = true;
    }

    pub fn clear_search(&mut self) {
        self.search_open = false;
        self.search.clear();
        self.search_query.clear();
    }

    /// Adds the current metrics to the sparkline history.
    pub fn record_sample(&mut self) {
        for (series, value) in [
            (&mut self.history.load, self.live.load_ratio()),
            (&mut self.history.mem, self.live.mem_ratio()),
        ] {
            series.push(value);
            let extra = series.len().saturating_sub(HISTORY_LEN);
            series.drain(..extra);
        }
    }

    pub fn toggle_favorite(&mut self, hub: Hub) {
        if let Some(pos) = self.favorites.iter().position(|&h| h == hub) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(hub);
        }
    }

    pub fn persist(&mut self, key: &str, value: serde_json::Value) {
        if crate::backend::set_setting(key, value) {
            self.backend_connected = true;
            self.set_status(format!("Saved {key}"));
        } else {
            self.set_status(format!("{key} was not saved: atmosd did not answer"));
        }
    }
}
