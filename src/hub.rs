//! The pages, in the order and groups of the sidebar.

/// A cluster of pages in the sidebar.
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
    pub const ALL: &'static [NavGroup] =
        &[NavGroup::Overview, NavGroup::Look, NavGroup::Input, NavGroup::Device, NavGroup::Apps, NavGroup::Admin];

    pub fn label(self) -> &'static str {
        match self {
            NavGroup::Overview => "Overview",
            NavGroup::Look => "Desktop",
            NavGroup::Input => "Input",
            NavGroup::Device => "Devices",
            NavGroup::Apps => "Apps",
            NavGroup::Admin => "Admin",
        }
    }
}

/// Each page: its group, its name on the command line, its title and what it is for.
macro_rules! hubs {
    ($($hub:ident $group:ident $slug:literal $label:literal $about:literal)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
        pub enum Hub { $($hub),* }

        impl Default for Hub {
            fn default() -> Hub {
                Hub::Home
            }
        }

        impl Hub {
            pub const ALL: &'static [Hub] = &[$(Hub::$hub),*];

            pub fn group(self) -> NavGroup {
                match self { $(Hub::$hub => NavGroup::$group),* }
            }

            pub fn slug(self) -> &'static str {
                match self { $(Hub::$hub => $slug),* }
            }

            pub fn label(self) -> &'static str {
                match self { $(Hub::$hub => $label),* }
            }

            pub fn description(self) -> &'static str {
                match self { $(Hub::$hub => $about),* }
            }
        }
    };
}

hubs! {
    Home          Overview "home"          "Home"          "This machine at a glance, and the settings you change most."
    Monitor       Overview "monitor"       "Monitor"       "Load, memory, traffic, and temperatures, live and over time."
    Sentinel      Overview "sentinel"      "Sentinel"      "Heavy programs, open ports, and anything that needs attention."
    Favorites     Overview "favorites"     "Favorites"     "Pages you added, in your own order."
    Appearance    Look     "appearance"    "Appearance"    "Theme, wallpaper, colors, app icons, and text."
    Displays      Look     "displays"      "Displays"      "Resolution, scale, brightness, and night light."
    Windows       Look     "windows"       "Windows"       "Gaps, borders, corners, blur, and tiling."
    Workspaces    Look     "workspaces"    "Workspaces"    "The windows on each workspace, and how to switch between them."
    Bar           Look     "bar"           "Bar"           "The bar, its clock and widgets, and the dock."
    Notifications Look     "notifications" "Notifications" "Notification banners, Do Not Disturb, and reminders."
    Profiles      Look     "profiles"      "Profiles"      "Saved sets of settings you can switch between."
    Input         Input    "input"         "Input"         "Mouse, touchpad, and keyboard."
    Keybindings   Input    "keybindings"   "Keybindings"   "Every keyboard shortcut on this desktop."
    Accessibility Input    "accessibility" "Accessibility" "Motion, contrast, cursor size, and zoom."
    Sound         Device   "sound"         "Sound"         "Volume, speakers, and microphones."
    Film          Device   "film"          "Film"          "HDR, color, and smooth motion, and how videos are played."
    Camera        Device   "camera"        "Camera"        "Zoom, focus, exposure, and color of your webcams."
    Capture       Device   "capture"       "Capture"       "Screenshots, screen recordings, and copying from the screen."
    Hardware      Device   "hardware"      "Hardware"      "Processor, memory, graphics, and other parts of this machine."
    Graphics      Device   "graphics"      "Graphics"      "Speed, power, fans, and memory of your graphics cards."
    Drivers       Device   "drivers"       "Drivers"       "Graphics drivers and firmware updates."
    Disks         Device   "disks"         "Disks"         "Disk space, drives, and drive health."
    Network       Device   "network"       "Network"       "Wi-Fi, addresses, DNS, and VPN."
    Bluetooth     Device   "bluetooth"     "Bluetooth"     "Pair and connect Bluetooth devices."
    Power         Device   "power"         "Power"         "Power profile, battery, and shutting down."
    Idle          Device   "idle"          "Idle"          "Screen dimming, screensaver, locking, and suspending."
    Defaults      Apps     "defaults"      "Defaults"      "Your default browser, terminal, editor, and coding agent."
    Agentic       Apps     "agentic"       "Agentic"       "Choose which coding agents can read and change your settings."
    Applications  Apps     "applications"  "Applications"  "Installed apps, and apps that start at login."
    Software      Apps     "software"      "Software"      "Installed packages and updates."
    Hooks         Apps     "hooks"         "Hooks"         "Scripts that Omarchy runs on certain events."
    Environment   Apps     "environment"   "Environment"   "Environment variables for the programs you start."
    System        Admin    "system"        "System"        "Hostname, time, region, and updates."
    Tweaks        Admin    "tweaks"        "Tweaks"        "Kernel and memory settings."
    Omafile       Admin    "omafile"       "Omafile"       "Save your settings to a file, or load them from one."
    Accounts      Admin    "accounts"      "Accounts"      "Your name, picture, password, and groups."
    Security      Admin    "security"      "Security"      "Firewall, remote access, and sign-in methods."
    Services      Admin    "services"      "Services"      "Programs that run in the background."
    Diagnostics   Admin    "diagnostics"   "Diagnostics"   "Problems on this machine, and a report to share."
    Changes       Admin    "changes"       "Changes"       "Everything changed in Atmos, and how to undo it."
}

impl Hub {
    pub fn from_slug(slug: &str) -> Option<Hub> {
        let lower = slug.trim().to_ascii_lowercase();
        let first = lower.split('/').next().unwrap_or(&lower);
        Hub::ALL.iter().copied().find(|h| h.slug() == first)
    }

    pub fn in_group(group: NavGroup) -> impl Iterator<Item = Hub> {
        Hub::ALL.iter().copied().filter(move |h| h.group() == group)
    }
}
