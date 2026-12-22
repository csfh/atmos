/// A handler that flips a boolean setting and saves it.
macro_rules! flip {
    ($field:ident, $key:literal) => {
        |s: &mut $crate::state::AppState| {
            let on = !s.settings.$field;
            s.settings.$field = on;
            s.persist($key, serde_json::json!(on));
        }
    };
}

/// A handler that stores a chosen string setting and saves it.
macro_rules! pick {
    ($field:ident, $key:literal) => {
        |s: &mut $crate::state::AppState, value: &'static str| {
            if s.settings.$field != value {
                s.settings.$field = value.into();
                s.persist($key, serde_json::json!(value));
            }
        }
    };
}

/// A slider over an integer setting.
macro_rules! whole {
    ($field:ident, $key:literal, $label:literal, $hint:literal, $min:literal..=$max:literal by $step:literal, $show:expr) => {
        $crate::ui::components::Num {
            key: $key,
            label: $label,
            hint: $hint,
            min: $min as f32,
            max: $max as f32,
            step: $step as f32,
            get: |s| s.$field as f32,
            set: |s, v| s.$field = v.round() as i32,
            show: $show,
        }
    };
}

mod apps;
mod device;
mod home;
mod input;
mod look;
mod system;

use rune::{Cx, El};

use crate::state::{AppState, Hub};
use crate::theme::Paint;

pub fn render_hub(s: &AppState, p: Paint, cx: &Cx<AppState>) -> El {
    match s.active_hub {
        // Overview
        Hub::Home => home::home(s, p, cx),
        Hub::Monitor => home::monitor(s, p),
        Hub::Sentinel => home::sentinel(p),
        Hub::Favorites => home::favorites(s, p),
        // Look
        Hub::Appearance => look::appearance(s, p),
        Hub::Displays => look::displays(s, p),
        Hub::Windows => look::windows(s, p),
        Hub::Workspaces => look::workspaces(p),
        Hub::Bar => look::bar(s, p),
        Hub::Notifications => look::notifications(s, p),
        Hub::Profiles => look::profiles(s, p),
        // Input
        Hub::Input => input::input(s, p),
        Hub::Keybindings => input::keybindings(p),
        Hub::Accessibility => input::accessibility(s, p),
        // Device
        Hub::Sound => device::sound(s, p),
        Hub::Capture => device::capture(p),
        Hub::Hardware => device::hardware(s, p),
        Hub::Drivers => device::drivers(p),
        Hub::Disks => device::disks(p),
        Hub::Network => device::network(s, p),
        Hub::Bluetooth => device::bluetooth(s, p),
        Hub::Power => device::power(s, p),
        Hub::Idle => device::idle(s, p),
        // Apps
        Hub::Defaults => apps::defaults(s, p),
        Hub::Agentic => apps::agentic(s, p),
        Hub::Applications => apps::applications(p),
        Hub::Software => apps::software(p),
        Hub::Hooks => apps::hooks(p),
        // Admin
        Hub::System => system::system(s, p),
        Hub::Tweaks => system::tweaks(p),
        Hub::Omafile => system::omafile(s, p),
        Hub::Accounts => system::accounts(s, p),
        Hub::Security => system::security(s, p),
        Hub::Services => system::services(s, p),
    }
}
