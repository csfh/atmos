//! The pages.

use super::Columns::{Amounts, Both, Switches, Value};
use super::{Arg, Drawing, Item, Section, While, list, lists, run, set, with};
use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::state::{Asks, Field};

macro_rules! page {
    ($name:ident $($title:literal [$($item:expr),* $(,)?])*) => {
        static $name: &[Section] = &[$(Section { title: $title, items: &[$($item),*] }),*];
    };
}

pub fn of(hub: Hub) -> &'static [Section] {
    match hub {
        Hub::Home => HOME,
        Hub::Monitor => MONITOR,
        Hub::Sentinel => SENTINEL,
        Hub::Favorites => FAVORITES,
        Hub::Appearance => APPEARANCE,
        Hub::Displays => DISPLAYS,
        Hub::Windows => WINDOWS,
        Hub::Workspaces => WORKSPACES,
        Hub::Bar => BAR,
        Hub::Notifications => NOTIFICATIONS,
        Hub::Profiles => PROFILES,
        Hub::Input => INPUT,
        Hub::Keybindings => KEYBINDINGS,
        Hub::Accessibility => ACCESSIBILITY,
        Hub::Sound => SOUND,
        Hub::Capture => CAPTURE,
        Hub::Hardware => HARDWARE,
        Hub::Drivers => DRIVERS,
        Hub::Disks => DISKS,
        Hub::Network => NETWORK,
        Hub::Bluetooth => BLUETOOTH,
        Hub::Power => POWER,
        Hub::Idle => IDLE,
        Hub::Defaults => DEFAULTS,
        Hub::Agentic => AGENTIC,
        Hub::Applications => APPLICATIONS,
        Hub::Software => SOFTWARE,
        Hub::Hooks => HOOKS,
        Hub::Environment => ENVIRONMENT,
        Hub::System => SYSTEM,
        Hub::Tweaks => TWEAKS,
        Hub::Omafile => OMAFILE,
        Hub::Accounts => ACCOUNTS,
        Hub::Security => SECURITY,
        Hub::Services => SERVICES,
        Hub::Diagnostics => DIAGNOSTICS,
        Hub::Changes => CHANGES,
    }
}

// Overview

/// Only shown where there are several.
pub const MOVE_APPS: &str = "Drag an app by its icon to move it.";

/// How to type a sequence, with a Compose key and without one.
pub const COMPOSE: &str = "Press the Compose key first, and then the keys shown, one after another.";
pub const NO_COMPOSE: &str = "If you have no Compose key yet, choose it for the Caps Lock key above.";

/// Only shown where the list has a search.
pub const BY_KEYS: &str = "To see what a key combination does, search for its keys, such as Super + W.";

/// What it is to keep a workspace open: with one display, and with several, where it needs one of them for that.
pub const KEEP_OPEN: &str = "A workspace that is kept open stays there even when it is empty.";
pub const KEEP_OPEN_ON: &str = "Choose a display for a workspace to keep it open even when it is empty.";

/// The share of a program is of one thread, that of the machine is of all.
const FULL: &str = "A program that keeps one processor thread fully busy shows 100%.";

page! { HOME
    "This machine" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemRestartNeeded,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft, M::DisksMounted,
    ]), Item::Draw(Drawing::Wellness, &[M::DiagnosticsProblems])]
    "Quick settings" [Item::Draw(Drawing::Quick, &[
        M::AppearanceDark, M::DisplaysNightLight, M::NotificationsDoNotDisturb, M::NetworkWifi, M::BluetoothPowered,
        M::AudioMuted, M::NetworkWifiName, M::BluetoothDevices,
    ])]
    "Favorites" [Item::Draw(Drawing::Favorites, &[])]
}

page! { MONITOR
    "Current usage" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemRestartNeeded,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft,
    ])]
    "Processor threads" [Item::Draw(Drawing::Threads, &[M::CpuThreadUsage, M::CpuUsage, M::CpuFrequency])]
    "Memory" [Item::Draw(Drawing::Memory, &[M::MemoryUsed, M::MemoryUsage, M::MemorySwapUsed, M::MemorySwapTotal])]
    "Usage history" [
        Item::Draw(Drawing::Span, &[]),
        Item::Note("Lines show the average. The lighter area reaches up to the highest value."),
        Item::Chart(M::CpuUsage, "Processor usage"),
        Item::Chart(M::SystemLoad, "System load"),
        Item::Chart(M::MemoryUsage, "Memory in use"),
        Item::Chart(M::NetworkReceived, "Download speed"),
        Item::Chart(M::NetworkSent, "Upload speed"),
        Item::Chart(M::DiskRead, "Disk read speed"),
        Item::Chart(M::DiskWritten, "Disk write speed"),
        Item::Chart(M::GpuUsage, "Graphics usage"),
        Item::Chart(M::GpuPower, "Graphics power"),
        Item::Chart(M::SensorsTemperature, "Temperatures"),
        Item::Chart(M::SensorsFans, "Fans"),
        Item::Chart(M::BatteryCharge, "Battery level"),
    ]
    "Busiest programs" [
        Item::Note(FULL),
        list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders(&["Processor", "Memory"])
            .heads("Program", Amounts(["Processor", "Memory"])).item(),
    ]
    "Temperature sensors" [
        list(&[M::SensorsTemperature, M::SensorsLimits], lists::temperatures, "No temperature sensors")
            .find("Search sensors").orders(&["Sensor", "Temperature"])
            .heads("Sensor", Amounts(["Temperature", "Limit"])).item(),
    ]
    "Fan speeds" [list(&[M::SensorsFans], lists::fans, "No fans").item()]
    "Graphics memory in use" [list(&[M::GpuMemoryUsed, M::HardwareGraphics], lists::graphics_memory, "No graphics card reports this").item()]
    "History recording" [
        set(M::HistoryCollecting, "Record history in the background",
            "Keeps recording while Atmos is closed. Turning this off leaves a gap in the charts."),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::Hardware), Item::Link(Hub::Disks)]
}

page! { SENTINEL
    "Needs attention" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Busiest programs" [
        Item::Note(FULL),
        list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders(&["Processor", "Memory"])
            .heads("Program", Amounts(["Processor", "Memory"])).item(),
    ]
    "Open ports" [
        list(&[M::NetworkListening, M::SecurityFirewall], lists::ports, "No open ports").item(),
        Item::Note("These programs accept connections. Other machines can reach the ones that are open to the network, unless the firewall blocks them."),
    ]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Security), Item::Link(Hub::Diagnostics)]
}

page! { FAVORITES "Favorite pages" [Item::Draw(Drawing::Favorites, &[])] }

// Look

page! { APPEARANCE
    "Theme" [Item::Draw(Drawing::Themes, &[M::AppearanceTheme, M::AppearanceThemes])]
    "More themes" [
        run(Action::AppearanceBrowseThemes, "Browse themes", "Opens omarchy.org/themes in your browser.", "Open").item(),
        run(Action::AppearanceAddTheme, "Add a theme", "Downloads a theme from its Git address, and applies it. Opens in a terminal window.", "Add")
            .fields(&[Field::new("address", "Git address").long().example("github.com/name/theme")]).item(),
        run(Action::AppearanceUpdateThemes, "Update added themes", "Gets their latest versions in a terminal window.", "Update").item(),
    ]
    "Wallpaper" [
        run(Action::AppearanceAddWallpaper, "Add a wallpaper", "Adds a picture or video to the current theme.", "Choose")
            .file(Asks::Open(&["png", "jpg", "jpeg", "webp", "gif", "mp4", "webm"]))
            .item(),
        set(M::AppearanceWallpaperIntros, "Play intro videos", "Some wallpapers have one. It plays when you log in or choose the wallpaper or its theme."),
        Item::Draw(Drawing::Wallpapers, &[M::AppearanceWallpaper, M::AppearanceWallpapers]),
    ]
    "Colors" [
        set(M::AppearanceDark, "Dark mode", "Asks apps to use their dark appearance. Changing the theme also sets this."),
        Item::Draw(Drawing::Accents, &[M::AppearanceAccent]),
    ]
    "App icons" [Item::Draw(Drawing::IconSets, &[M::AppearanceIcons, M::AppearanceIconSets])]
    "More icon sets" [
        run(Action::AppearanceAddIconSet, "Add an icon set", "Downloads an icon set from its Git address, and applies it. Opens in a terminal window.", "Add")
            .fields(&[Field::new("address", "Git address").long().example("github.com/name/icons")]).item(),
        run(Action::AppearanceUpdateIconSets, "Update added icon sets", "Gets their latest versions in a terminal window.", "Update").item(),
    ]
    "Fonts and text" [
        set(M::AppearanceFont, "Font", "Used in terminals, the bar, and menus."),
        set(M::AppearanceTextSize, "Text size", "Used in the bar, menus, terminals, and many apps."),
    ]
    "Boot and login" [run(Action::SystemBootColors, "Boot and login screens", "Applies the theme's colors to them. Asks for your password.", "Apply colors").item()]
    "Related" [Item::Link(Hub::Accessibility)]
}

page! { DISPLAYS
    "Connected displays" [
        // The list below reads what it shows.
        Item::Draw(Drawing::Arrangement, &[]),
        list(&[M::DisplaysConnected, M::DisplaysLight], lists::displays, "No display was found").item(),
        run(Action::DisplaysIdentify, "Identify displays", "Shows each display's name on it.", "Identify").item(),
        Item::Note("Changes are undone after 15 seconds unless you keep them, in case the screen goes dark."),
    ]
    "Brightness and night light" [
        set(M::DisplaysBrightness, "Brightness", ""),
        set(M::DisplaysNightLight, "Night light", "Warms the screen to ease your eyes in the evening."),
        set(M::DisplaysNightLightSchedule, "Night light schedule", "Turns night light on and off at the same time every day."),
        set(M::DisplaysNightLightTemperature, "Color temperature", "Lower values are warmer."),
    ]
    "Related" [Item::Link(Hub::Workspaces)]
}

page! { WINDOWS
    "Preview" [Item::Draw(Drawing::Desktop, DESKTOP)]
    "Gaps, borders, and corners" [
        set(M::WindowsNoGaps, "Remove gaps and borders", "Also makes corners sharp, like Omarchy's shortcut for window gaps."),
        set(M::WindowsGapsIn, "Inner gaps", "Space between windows."),
        set(M::WindowsGapsOut, "Outer gaps", "Space between windows and the screen edge."),
        set(M::WindowsBorder, "Border", "Thickness of the window outline."),
        set(M::WindowsCorners, "Corners", ""),
    ]
    "Layout and effects" [
        set(M::WindowsLayout, "Tiling layout", "Dwindle splits the space in half. Scrolling puts windows in a row."),
        set(M::WindowsSingleSquare, "Keep a single window square", "A window that is alone doesn't fill the width of a wide screen."),
        set(M::WindowsAnimations, "Animations", "Animates windows, menus, and the bar. Turning this off can also turn off blur and shadows."),
        set(M::WindowsTransparency, "Window transparency", "Transparent is subtle. Glassy blurs what is behind."),
        set(M::WindowsBlur, "Blur", "Blurs what is behind transparent windows."),
        set(M::WindowsBlurSize, "Blur strength", "How strongly the background is blurred."),
        set(M::WindowsShadow, "Shadows", ""),
        set(M::WindowsDimInactive, "Dim other windows", "Darkens every window except the active one."),
        set(M::WindowsInactiveOpacity, "Opacity of other windows", "100% is fully opaque."),
    ]
    "Tiling layout for each workspace" [
        Item::Note("Default is the tiling layout chosen above."),
        list(&[M::WorkspacesLayouts], lists::layouts, "No workspaces").item(),
    ]
    "Related" [Item::Link(Hub::Workspaces), Item::Link(Hub::Accessibility)]
}

/// What the drawing of the desktop shows.
const DESKTOP: &[M] = &[
    M::AppearanceWallpaper,
    M::AppearanceWallpapers,
    M::WindowsGapsIn,
    M::WindowsGapsOut,
    M::WindowsBorder,
    M::WindowsCorners,
    M::WindowsRounding,
    M::WindowsTransparency,
    M::WindowsLayout,
    M::WindowsBlur,
    M::WindowsBlurSize,
    M::BarPosition,
    M::BarHeight,
    M::BarWidth,
    M::BarBackground,
    M::BarVisible,
];

page! { WORKSPACES
    "All workspaces" [
        Item::Note(KEEP_OPEN),
        Item::Note(KEEP_OPEN_ON),
        list(&[M::WorkspacesRules, M::DisplaysConnected, M::WorkspacesOpen], lists::workspaces, "No workspaces").heads("Workspace", Switches("Keep open")).item(),
    ]
    "Switching workspaces" [
        set(M::WorkspacesSwipe, "Three-finger swipe", "Swipe with three fingers on the touchpad to switch workspaces."),
        set(M::WorkspacesBackAndForth, "Return to the previous workspace", "Selecting the current workspace again takes you back to the previous one."),
    ]
    "Related" [Item::Link(Hub::Displays), Item::Link(Hub::Windows)]
}

page! { BAR
    "Preview" [Item::Draw(Drawing::Desktop, DESKTOP)]
    "Position and size" [
        set(M::BarVisible, "Show the bar", ""),
        set(M::BarPosition, "Position", ""),
        set(M::BarBackground, "Background", "How much of the wallpaper shows through."),
        set(M::BarHeight, "Height", "Used when the bar is at the top or bottom."),
        set(M::BarWidth, "Width", "Used when the bar is on the left or right."),
    ]
    "Clock" [
        set(M::BarClock, "Clock format", "Examples for a Sunday in May at 2:30 in the afternoon."),
        set(M::BarClockSide, "Clock format on a side bar", "Used when the bar is on the left or right."),
        set(M::BarWeekStart, "First day of the week", "In the clock's calendar. Automatic follows your date format."),
    ]
    "Weather" [
        set(M::BarWeatherLocation, "Weather location", "A city. Leave this empty to detect it from your internet connection."),
        set(M::BarWeatherUnits, "Weather units", "Automatic uses what is common in the country."),
    ]
    "Dock" [
        set(M::DockVisibility, "Show the dock", "A hidden dock appears when you point at its edge."),
        set(M::DockPosition, "Dock position", ""),
        set(M::DockBackground, "Dock background", "Automatic is clear until a window opens, then glassy."),
    ]
    "Apps in the dock" [
        Item::Note(MOVE_APPS),
        list(&[M::DockPinned, M::AppsInstalled, M::DockApps], lists::docked, "No apps in the dock").item(),
    ]
    "Widgets on the bar" [
        run(Action::BarAddPlugin, "Add a plugin", "Adds a widget by its Git address. Opens in a terminal window.", "Add").item(),
        run(Action::BarUpdatePlugins, "Update added plugins", "Shows what changes before you confirm. Opens in a terminal window.", "Update").item(),
        Item::Note("Drag a widget along the bar to move it. Dragging it off the bar removes it and its settings."),
        list(&[M::BarWidgets], lists::widgets, "No widgets").find("Search widgets").heads("Widget", Switches("On the bar")).item(),
    ]
    "Troubleshooting" [
        run(Action::BarRestart, "Restart the bar and dock", "Also restarts notifications and the wallpaper. Your programs keep running.", "Restart").item(),
    ]
}

page! { NOTIFICATIONS
    "Notification banners" [
        set(M::NotificationsDoNotDisturb, "Do Not Disturb", "Hides notification banners until you turn this off."),
        run(Action::NotificationsShowRecent, "Show recent notifications", "Brings back up to 6 from the last 24 hours, including those hidden by Do Not Disturb.", "Show").item(),
        run(Action::NotificationsTest, "Send a test banner", "Shows where notifications appear on the screen.", "Send").item(),
        run(Action::NotificationsClear, "Clear all banners", "Dismisses every notification on the screen.", "Clear").item(),
    ]
    "Reminders" [
        run(Action::NotificationsAddReminder, "Add a reminder", "Shows a banner, unless Do Not Disturb is on. Logging out or restarting cancels it.", "Add")
            .fields(&[Field::new("minutes", "Time until the reminder").example("30 min or 1 h 20 min"), Field::new("message", "Message").optional().example("Check the oven")]).item(),
        list(&[M::NotificationsReminders], lists::reminders, "No reminders").item(),
    ]
}

page! { PROFILES
    "Saved profiles" [
        run(Action::ProfilesSave, "Save the current settings", "Creates a profile from your appearance, windows, bar, input, idle, and default app settings.", "Save")
            .fields(&[Field::new("name", "Name").example("Work")]).item(),
        list(&[M::ProfilesSaved], lists::profiles, "No profiles yet").item(),
        Item::Note("Profiles don't include settings that need your password, such as the firewall."),
    ]
    "Related" [Item::Link(Hub::Omafile)]
}

// Input

page! { INPUT
    "Pointer" [
        set(M::InputSensitivity, "Pointer speed", "0 is the default speed."),
        set(M::InputAcceleration, "Pointer acceleration", "Flat ignores how fast you move the mouse."),
        set(M::InputNaturalScroll, "Natural scrolling", "Content moves in the same direction as your fingers, like on a phone."),
        set(M::InputScrollFactor, "Scroll distance", ""),
        set(M::InputLeftHanded, "Left-handed mouse", "Swaps the left and right mouse buttons. Asks you to confirm."),
    ]
    "Touchpad" [
        set(M::InputTouchpadNaturalScroll, "Natural scrolling on the touchpad", ""),
        set(M::InputTapToClick, "Tap to click", "A light tap counts as a click."),
        set(M::InputDisableWhileTyping, "Disable touchpad while typing", ""),
        set(M::InputTouchpadScrollFactor, "Scroll distance on the touchpad", ""),
    ]
    "Keyboard" [
        set(M::InputLayout, "Keyboard layout", "Asks you to confirm a new layout."),
        set(M::InputCapsLock, "Caps Lock key", "Compose turns the next keys you press into an accent or a symbol."),
        set(M::InputRepeatDelay, "Repeat delay", "How long to hold a key before it repeats."),
        set(M::InputRepeatRate, "Repeat rate", "How often a held key repeats."),
        set(M::InputNumlock, "Turn on Num Lock at startup", ""),
    ]
    "Connected devices" [list(&[M::InputDevices], lists::devices, "No devices").item()]
    "Compose sequences" [
        run(Action::InputAddCompose, "Add a sequence", "Types a symbol or a line of text. Sequences you add are listed first.", "Add")
            .fields(&[
                Field::new("keys", "Keys").example("Space n"),
                Field::new("text", "Text").example("name@example.com"),
            ]).item(),
        Item::Note(COMPOSE),
        Item::Note(NO_COMPOSE),
        list(&[M::InputCompose], lists::sequences, "No sequences").find("Search sequences").item(),
    ]
    "Related" [Item::Link(Hub::Accessibility)]
}

page! { KEYBINDINGS
    "Desktop shortcuts" [
        run(Action::KeysAddShortcut, "Add a shortcut", "Runs a command. Shortcuts you add are listed first.", "Add")
            .fields(&[
                Field::new("keys", "Keys").example("Super + Shift + R"),
                Field::new("name", "Name").example("System monitor"),
                Field::new("command", "Command").long().example("xdg-terminal-exec -e btop"),
            ]).item(),
        Item::Note(BY_KEYS),
        list(&[M::KeysShortcuts], lists::shortcuts, "No shortcuts").find("Search all shortcuts").holds("desktop shortcuts").kept().item(),
    ]
    "Atmos shortcuts" [list(&[], lists::own_shortcuts, "").along("list keys.shortcuts").item()]
}

page! { ACCESSIBILITY
    "Vision and motion" [
        set(M::AccessibilityReduceMotion, "Reduce motion", "Turns off animations in apps that offer it. For the desktop, use Animations on the Windows page."),
        set(M::AccessibilityHighContrast, "High contrast", "Stronger text, borders, and outlines in apps that offer it."),
        set(M::AccessibilityCursorSize, "Cursor size", ""),
        set(M::AccessibilityZoom, "Zoom", "Enlarges the screen around the pointer."),
    ]
    "Related" [Item::Link(Hub::Appearance), Item::Link(Hub::Windows), Item::Link(Hub::Input)]
}

// Device

page! { SOUND
    "Output" [
        set(M::AudioOutput, "Output device", ""),
        set(M::AudioVolume, "Volume", ""),
        set(M::AudioMuted, "Mute", ""),
        run(Action::AudioTest, "Test the sound", "Plays a tone on the left, then one on the right.", "Play").item(),
    ]
    "Program volume" [list(&[M::AudioPrograms], lists::sounding, "No programs are playing sound").item()]
    "Microphone" [
        set(M::AudioInput, "Input device", ""),
        set(M::AudioMicrophoneVolume, "Microphone volume", ""),
        set(M::AudioMicrophoneMuted, "Mute microphone", ""),
        set(M::AudioMicrophoneUse, "Programs using the microphone", ""),
        run(Action::AudioTestMicrophone, "Test the microphone", "Records for 3 seconds, then plays it back.", "Record").item(),
    ]
    "Troubleshooting" [
        run(Action::AudioRestart, "Restart audio", "Use this when sound stops working. Anything that is playing is interrupted.", "Restart").item(),
    ]
    "Related" [Item::Link(Hub::Capture), Item::Link(Hub::Bluetooth)]
}

page! { CAPTURE
    "Screenshots" [
        run(Action::CaptureScreenshot, "Capture part of the screen", "Drag to select an area, or click a window.", "Capture")
            .args(&[("area", Arg::Text("smart"))]).item(),
        run(Action::CaptureScreenshot, "Capture the whole screen", "Captures the screen that this window is on.", "Capture").args(&[("area", Arg::Text("fullscreen"))]).item(),
        set(M::CaptureScreenshotFolder, "Save screenshots in", ""),
        set(M::CaptureScreenshotFormat, "Screenshot format", "Other formats keep the original PNG for a minute."),
    ]
    "Copy from the screen" [
        run(Action::CaptureText, "Copy text", "Drag to select an area. The text in it is copied, also from pictures and videos.", "Select").item(),
        run(Action::CaptureQr, "Scan a QR code", "Drag to select the code. What it contains is copied, such as a web address.", "Select").item(),
        run(Action::CaptureColor, "Pick a color", "Click anywhere on the screen. The code of that color is copied, such as #89b4fa.", "Pick").item(),
    ]
    "Clipboard" [
        run(Action::CaptureShowClipboard, "Clipboard history", "Shows what you copied last. The trash button in that window clears it.", "Show").item(),
    ]
    "Screen recordings" [
        run(Action::CaptureRecord, "Record part of the screen", "Drag to select an area, or click a window.", "Record")
            .args(&[("fullscreen", Arg::Flag(false))]).item(),
        run(Action::CaptureRecord, "Record the whole screen", "Records the screen that this window is on.", "Record")
            .args(&[("fullscreen", Arg::Flag(true))]).item(),
        with(M::CaptureRecording, "Recording status", "", &[
            (While::Is(true), run(Action::CaptureStop, "Stop recording", "", "Stop")),
        ]),
        set(M::CaptureRecordingSound, "Recording sound", "Desktop is the sound that your programs play."),
        set(M::CaptureRecordingWebcam, "Webcam picture", "Shown in the bottom right corner of recordings."),
        set(M::CaptureRecordingFolder, "Save recordings in", ""),
        set(M::CaptureRecordingFormat, "Recording format", "GIFs have no sound, so an MP4 is kept too."),
    ]
    "Webcam" [set(M::CaptureWebcamUse, "Programs using the webcam", "")]
    "Related" [Item::Link(Hub::Sound)]
}

page! { HARDWARE
    "" [Item::Draw(Drawing::Machine, &[M::HardwareForm, M::HardwareModel, M::SystemKernel, M::SystemHostname])]
    "Main components" [
        set(M::HardwareProcessor, "Processor", ""),
        set(M::HardwareThreads, "Processor cores", ""),
        set(M::MemoryTotal, "Memory", "Without what the firmware and graphics reserve."),
        set(M::HardwareMainboard, "Mainboard", ""),
        set(M::HardwareBios, "Firmware", ""),
    ]
    "Graphics cards" [list(&[M::HardwareGraphics], lists::graphics, "No graphics card").item()]
    "Memory modules" [list(&[M::HardwareMemory], lists::memory, "No memory modules").item()]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Drivers), Item::Link(Hub::Disks), Item::Link(Hub::System)]
}

page! { DRIVERS
    "Graphics drivers" [
        list(&[M::HardwareGraphics], lists::graphics_drivers, "No graphics card").heads("Graphics card", Value("Driver")).item(),
        set(M::DriversMesa, "Mesa version", "Draws 3D graphics on AMD and Intel cards."),
    ]
    "Firmware updates" [
        run(Action::DriversUpdateFirmware, "Update firmware", "Checks for new firmware and installs it. Opens in a terminal window.", "Update").item(),
        // Only what has an update is listed, whatever else could have one.
        list(&[M::DriversFirmware], lists::firmware, "No firmware updates available").heads("Device", Value("Version")).item(),
    ]
    "Related" [Item::Link(Hub::Hardware)]
}

page! { DISKS
    "Disk space" [
        run(Action::DisksShowUsage, "Disk usage", "Shows which files and folders take up the most space. Opens in disktree.", "Open").item(),
        list(&[M::DisksMounted], lists::mounts, "No mounted disks").item(),
        with(M::DisksTrash, "Trash", "Takes up space until you empty it.", &[
            (While::Not("Empty"), run(Action::DisksEmptyTrash, "Empty the trash", "", "Empty")
                .confirm("Everything in it is deleted for good, also on other drives. This can't be undone.")),
        ]),
    ]
    "Drives" [list(&[M::DisksDrives, M::DisksMounted], lists::drives, "No drives").item()]
    "Disk activity" [
        set(M::DiskRead, "Read speed", ""),
        set(M::DiskWritten, "Write speed", ""),
        run(Action::DisksSpeedTest, "Drive speed test", "Tests the drive that holds your home folder. Takes about 20 seconds.", "Start").item(),
    ]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Hardware)]
}

page! { NETWORK
    "Wi-Fi" [
        set(M::NetworkWifi, "Wi-Fi", ""),
        run(Action::NetworkWifiScan, "Scan for networks", "Refreshes the list of nearby networks.", "Scan").item(),
        list(&[M::NetworkWifiNetworks], lists::wifi, "No networks nearby").item(),
        run(Action::NetworkWifiJoin, "Connect to another network", "Use this for a network that hides its name.", "Connect")
            .fields(&[Field::new("name", "Name"), Field::new("password", "Password").secret().optional()]).item(),
    ]
    "Network connection" [
        set(M::NetworkConnection, "Connection type", ""),
        set(M::NetworkAddress, "IP address", ""),
        set(M::NetworkGateway, "Router address", ""),
        set(M::NetworkReceived, "Download speed", ""),
        set(M::NetworkSent, "Upload speed", ""),
    ]
    "DNS" [
        set(M::NetworkDns, "DNS provider", "Looks up website addresses. Asks for your password."),
        set(M::NetworkDnsServers, "DNS servers", ""),
    ]
    "VPN" [list(&[M::NetworkVpns], lists::vpns, "No VPN is set up").heads("Name", Switches("Connected")).item()]
    "Internet speed" [run(Action::NetworkSpeedTest, "Speed test", "Measures your download and upload speed.", "Start").item()]
    // Last, as containers add to it and take from it while they run.
    "Network adapters" [list(&[M::NetworkInterfaces], lists::interfaces, "No network adapters").item()]
    "Related" [Item::Link(Hub::Bluetooth), Item::Link(Hub::Security)]
}

page! { BLUETOOTH
    "Bluetooth adapter" [set(M::BluetoothPowered, "Bluetooth", "")]
    "Paired devices" [list(&[M::BluetoothDevices], lists::paired, "No paired devices").item()]
    "Nearby devices" [
        run(Action::BluetoothScan, "Scan for devices", "Put the device in pairing mode first.", "Scan").item(),
        list(&[M::BluetoothNearby], lists::nearby, "No new devices nearby").item(),
    ]
    "Related" [Item::Link(Hub::Sound), Item::Link(Hub::Network)]
}

/// What to know before a session ends.
const CLOSES: &str = "Your programs will be closed. Unsaved work may be lost.";

page! { POWER
    "Performance" [set(M::PowerProfile, "Power profile", "Balances speed and power use.")]
    "Battery" [
        set(M::BatteryCharge, "Battery level", ""),
        set(M::BatteryState, "Charging status", ""),
        set(M::BatteryTimeLeft, "Time remaining", ""),
        set(M::BatteryChargeLimit, "Limit charging", "Stops charging before the battery is full, which extends its life."),
    ]
    "Lock, suspend, and shut down" [
        run(Action::PowerLock, "Lock", "Locks the screen. Your programs keep running.", "Lock").item(),
        run(Action::PowerSuspend, "Suspend", "Puts the machine to sleep. Your programs stay open.", "Suspend").item(),
        run(Action::PowerHibernate, "Hibernate", "Turns the machine off. Your programs are open again when you start it.", "Hibernate").item(),
        run(Action::PowerLogOut, "Log out", "Closes your programs. The machine stays on.", "Log out").confirm(CLOSES).item(),
        run(Action::PowerRestart, "Restart", "Closes your programs, and starts the machine again.", "Restart").confirm(CLOSES).item(),
        run(Action::PowerFirmware, "Restart into firmware settings", "Opens the BIOS or UEFI settings when the machine starts again.", "Restart").confirm(CLOSES).item(),
        run(Action::PowerShutDown, "Shut down", "Closes your programs, and turns the machine off.", "Shut down").confirm(CLOSES).item(),
    ]
    "Hibernation" [
        with(M::PowerHibernationSpace, "Reserved disk space", "Hibernating saves your memory here while the machine is off.", &[
            (While::Not("None"), run(Action::PowerRemoveHibernation, "Remove hibernation", "", "Remove")
                .confirm("Frees the reserved disk space. The machine can't hibernate until you set it up again. Opens in a terminal window.")),
        ]),
    ]
    "Related" [Item::Link(Hub::Idle)]
}

page! { IDLE
    "When the machine is idle" [
        set(M::IdleStayAwake, "Stay awake", "Prevents dimming, locking, and suspending while this is on."),
        set(M::IdleDim, "Dim the screen after", "The brightness is restored when you return."),
        set(M::IdleScreensaverEnabled, "Screensaver", ""),
        set(M::IdleScreensaver, "Start the screensaver after", "Counted from your last use of the machine."),
        set(M::IdleLock, "Lock the screen after", "The screen is also locked before suspending."),
        set(M::IdleSuspend, "Suspend after", "Waits while an app keeps the machine awake."),
    ]
    "Screensaver" [
        run(Action::IdleShowScreensaver, "Start the screensaver now", "Fills every display, also while Screensaver is off.", "Start").item(),
        with(M::IdleScreensaverText, "Screensaver text", "Opens in your editor.", &[
            (While::Always, run(Action::IdleEditScreensaver, "Edit the screensaver text", "", "Edit")),
            (While::Says("Custom"), run(Action::IdleRestoreScreensaver, "Restore the Omarchy logo", "", "Restore")
                .confirm("Your text goes to the trash.")),
        ]),
        run(Action::IdleDrawScreensaver, "Make the text from a picture", "Takes a PNG or SVG. A custom text goes to the trash.", "Choose")
            .file(Asks::Open(&["png", "svg"])).item(),
    ]
    "System menu" [set(M::IdleSuspendInMenu, "Show Suspend in the system menu", "Adds Suspend to Omarchy's system menu.")]
    "Related" [Item::Link(Hub::Power)]
}

// Apps

page! { DEFAULTS
    "Default apps" [
        set(M::DefaultsBrowser, "Browser", ""),
        set(M::DefaultsTerminal, "Terminal", ""),
        set(M::DefaultsEditor, "Editor", ""),
        set(M::DefaultsAgent, "Coding agent", ""),
        Item::Note("Only installed apps are listed."),
    ]
    "Related" [Item::Link(Hub::Agentic), Item::Link(Hub::Applications)]
}

page! { AGENTIC
    "Coding agents" [
        Item::Note("Connected agents can read these pages and change appearance, sound, input, and window settings. They can't see environment variables, reminders, or Compose sequences, or change security, accounts, or the kernel. They connect through an MCP server, which `atmos mcp` starts."),
        list(&[M::AgentsInstalled], lists::agents, "No coding agents are installed").heads("Coding agent", Switches("Connected")).item(),
    ]
    "Related" [Item::Link(Hub::Defaults), Item::Link(Hub::Changes)]
}

page! { APPLICATIONS
    "Startup apps" [list(&[M::AppsStartup], lists::startup, "No apps start at login").heads("App", Switches("Starts at login")).item()]
    "Installed apps" [
        run(Action::AppsAddWeb, "Add a web app", "Opens a website in its own window, with the website's icon.", "Add")
            .fields(&[Field::new("name", "Name").example("Wikipedia"), Field::new("address", "Website address").example("wikipedia.org")]).item(),
        run(Action::AppsAddTerminal, "Add a terminal app", "Runs a command in a terminal window when you open it.", "Add")
            .fields(&[Field::new("name", "Name").example("System monitor"), Field::new("command", "Command").long().example("btop")]).item(),
        list(&[M::AppsInstalled], lists::apps, "No apps").find("Search apps").orders(&["App", "Starts at login"]).heads("App", Switches("Starts at login")).kept().item(),
    ]
}

page! { SOFTWARE
    "Updates" [
        run(Action::SoftwareCheckUpdates, "Check for updates", "The list is also refreshed every hour.", "Check").item(),
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update").item(),
        list(&[M::SoftwareUpdates], lists::updates, "Everything is up to date").well().find("Search updates").heads("Package", Value("Version")).kept().item(),
    ]
    "Installed packages" [
        run(Action::SoftwareAdd, "Install a package", "Choose one in Omarchy's package search. Opens in a terminal window.", "Browse").item(),
        list(&[M::SoftwarePackages], lists::packages, "No packages").find("Search packages").orders(&["Package", "Size"]).long()
            .heads("Package", Amounts(["Version", "Size"])).item(),
    ]
}

page! { HOOKS
    "Hook scripts" [
        run(Action::HooksAdd, "Add a script", "Runs a Bash script when something happens.", "Choose an event")
            .each(("event", &["theme-set", "font-set", "post-boot", "post-update", "battery-low", "pre-refresh-pacman"], lists::happens))
            .file(Asks::Open(&[])).item(),
        run(Action::HooksOpenFolder, "Scripts folder", "Each event has a folder in `~/.config/omarchy/hooks`.", "Open").item(),
        list(&[M::HooksScripts], lists::hooks, "No scripts").find("Search scripts").heads("Script", Switches("Runs")).item(),
    ]
}

page! { ENVIRONMENT
    "Environment variables" [
        run(Action::EnvironmentSet, "Add a variable", "Applies to programs you open from now on. Variables you set are listed first.", "Add")
            .fields(&[Field::new("name", "Name").example("EDITOR"), Field::new("value", "Value").long().named().example("nvim")]).item(),
        list(&[M::EnvironmentVariables], lists::variables, "No variables").find("Search variables").kept().item(),
    ]
}

// Admin

page! { SYSTEM
    "About this machine" [
        set(M::SystemHostname, "Hostname", "The name of this machine on the network. Asks for your password."),
        set(M::SystemOmarchy, "Omarchy version", ""),
        set(M::SystemKernel, "Kernel version", ""),
        set(M::SystemUptime, "Uptime", ""),
    ]
    "Time and region" [
        set(M::SystemTimezone, "Time zone", "Asks for your password."),
        set(M::SystemNetworkTime, "Set the time automatically", "Asks for your password."),
        with(M::SystemClock, "Clock", "Compared with internet time.", &[
            (While::Says("Not synchronized"), run(Action::SystemSynchronizeClock, "Synchronize the clock", "", "Synchronize")),
        ]),
        set(M::SystemLanguage, "Language", "Used by newly opened apps, but not by Atmos."),
        set(
            M::SystemFormats,
            "Date and number format",
            "Also sets currency, units, and paper size for newly opened apps.",
        ),
    ]
    "Updates" [
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update")
            .count(M::SoftwareUpdates, lists::waiting).item(),
        set(M::SystemAutomaticUpdates, "Update automatically", "Updates at night, or later if the machine was off, and creates a snapshot first. Asks for your password only once."),
        set(M::SystemUpdateReminder, "Notify me about updates", "Checks for updates once a day."),
        with(M::SystemRestartNeeded, "Restart needed", "", &[
            (While::Not("No"), run(Action::PowerRestart, "Restart now", "", "Restart")
                .confirm(CLOSES)),
        ]),
    ]
    "Update channel" [
        Item::Note("Which releases of Omarchy this machine gets."),
        list(&[M::SystemChannels], lists::channels, "No update channels").item(),
    ]
    "Snapshots" [
        run(Action::SystemSnapshot, "Create a snapshot", "Saves the system as it is now, in case an update goes wrong. Opens in a terminal window.", "Create").item(),
        run(Action::SystemRestoreSnapshot, "Restore a snapshot", "Returns the system to a snapshot that you choose. Opens in a terminal window.", "Restore").item(),
    ]
    "Related" [Item::Link(Hub::Hardware), Item::Link(Hub::Software), Item::Link(Hub::Diagnostics)]
}

page! { TWEAKS
    "Memory and disk writes" [
        Item::Note("Every setting on this page asks for your password, except crash notifications."),
        set(M::TweaksSwappiness, "Swappiness", "Lower values keep programs in memory instead of swap. Linux\u{a0}default:\u{a0}60."),
        set(M::TweaksCachePressure, "Cache pressure", "How readily the kernel clears cached file names. Linux\u{a0}default:\u{a0}100."),
        set(M::TweaksDirtyBackground, "Background write threshold", "Memory that unwritten data can fill before writing starts. Linux\u{a0}default:\u{a0}10%."),
        set(M::TweaksDirtyRatio, "Unwritten data limit", "Beyond this, programs wait until unwritten data is on the disk. Linux\u{a0}default:\u{a0}20%."),
    ]
    "Files and crash reports" [
        set(M::TweaksFileWatches, "File watch limit", "How many files programs such as editors can watch. Arch\u{a0}Linux default:\u{a0}524,288."),
        set(M::TweaksTrim, "Weekly TRIM", "Tells SSDs which space is free once a week, which keeps them fast."),
        set(M::TweaksCrashReports, "Notify me about crashes", ""),
    ]
    "Related" [Item::Link(Hub::Diagnostics)]
}

page! { OMAFILE
    "Settings file" [
        run(Action::OmafileSave, "Save settings to a file", "Writes your settings as Markdown, which you can read, keep, and share.", "Save as")
            .file(Asks::Save("omafile.md")).item(),
        run(Action::OmafileUse, "Load settings from a file", "Shows what would change before replacing your settings.", "Choose")
            .file(Asks::Open(&["md"])).item(),
        Item::Note("The file contains no passwords, and can't change settings that need one."),
    ]
    "Related" [Item::Link(Hub::Profiles), Item::Link(Hub::Changes)]
}

page! { ACCOUNTS
    "Your account" [
        set(M::AccountsFullName, "Full name", "Asks for your password."),
        set(M::AccountsUser, "Username", ""),
        with(M::AccountsPicture, "Picture", "Shown on the login screen.", &[
            (While::Always, run(Action::AccountsSetPicture, "Change the picture", "", "Choose")
                .file(Asks::Open(&["png", "jpg", "jpeg", "webp"]))),
        ]),
        run(Action::AccountsPassword, "Password", "An encrypted system drive gets the same password. Opens in a terminal window, so Atmos never sees it.", "Change").item(),
    ]
    "Git" [
        set(M::AccountsGitName, "Git name", "Shown on your commits."),
        set(M::AccountsGitEmail, "Git email", "Shown on your commits."),
        Item::Note("The Compose sequences Space n and Space e type what you set here."),
    ]
    "Your groups" [list(&[M::AccountsGroups, M::AccountsUser], lists::groups, "No groups").item()]
    "Related" [Item::Link(Hub::Security)]
}

page! { SECURITY
    "Network access" [
        set(M::SecurityFirewall, "Firewall", "Blocks incoming connections you haven't allowed. Asks for your password."),
        run(Action::SecuritySetUpSsh, "Set up SSH", "Adds a key for signing in, turns off passwords for SSH, and opens the firewall. Opens in a terminal window.", "Set up").item(),
        set(M::SecuritySshServer, "SSH server", "Lets other machines sign in to this one. Asks for your password."),
        set(M::SecuritySshSignIn, "SSH sign-in method", "Keys are safer than a password. Set up SSH allows only keys."),
        set(M::SecuritySshCommand, "SSH sign-in command", ""),
    ]
    "Sign-in methods" [
        with(M::SecurityFingerprint, "Fingerprint", "Approves system changes and unlocks the screen instead of your password.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpFingerprint, "Set up a fingerprint", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveFingerprint, "Remove the fingerprint", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
        with(M::SecurityKey, "Security key", "Approves system changes instead of your password, but doesn't unlock the screen.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpKey, "Set up a security key", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveKey, "Remove the security key", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
    ]
    "SSH keys" [set(M::SecuritySshAgent, "SSH agent", "Can remember the passphrases of your keys. Works everywhere after you log in again.")]
    "Administrator access" [
        with(M::SecurityPasswordlessSudo, "Skip password prompts", "Lets every program you run make system changes for 15 minutes.", &[
            (While::Is(false), run(Action::SecurityPasswordlessMinutes, "Allow skipping passwords for 15 minutes", "", "Allow")
                .confirm("Meanwhile, any program you run can change the whole system without asking.")),
        ]),
        with(M::SecurityPasswordlessDocker, "Docker without a password", "Lets every program you run control the whole machine. Changes apply after a restart.", &[
            (While::Is(false), run(Action::SecurityAllowDocker, "Allow Docker without a password", "", "Allow")
                .confirm("Through Docker, any program you run can change the whole system without asking.")),
            (While::Is(true), run(Action::SecurityRestrictDocker, "Ask for a password to use Docker", "", "Turn off")),
        ]),
    ]
    "Startup and encryption" [
        set(M::SecuritySecureBoot, "Secure Boot", "Lets only signed systems start. You change it in the machine's firmware."),
        set(M::SecurityDriveEncryption, "System drive encryption", "Protects your files if the drive is stolen."),
        with(M::SecurityPasswordlessStart, "Start without a password", "Unlocks the system drive by itself. The screen isn't locked after sleep either.", &[
            (While::Says("Off"), run(Action::SecurityAllowPasswordlessStart, "Allow starting without a password", "", "Allow")
                .confirm("Anyone who has this machine can then start it and read your files. You choose for how long in a terminal window.")),
            (While::Not("Off"), run(Action::SecurityStopPasswordlessStart, "Ask for a password at startup", "", "Turn off")),
        ]),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::Network), Item::Link(Hub::Accounts)]
}

page! { SERVICES
    "Your services" [
        // Most have none, and nothing else would say why.
        Item::Note("Most services without a switch start when something needs them."),
        list(&[M::ServicesUser], lists::user_services, "No services").find("Search your services").orders(&["Status", "Service", "Starts at login"])
            .heads("Service", Both("Status", "Starts at login")).kept().item(),
    ]
    "System services" [
        Item::Note("Changes ask for your password. Most services without a switch start when something needs them."),
        list(&[M::ServicesSystem], lists::system_services, "No services").find("Search system services").orders(&["Status", "Service", "Starts at boot"])
            .heads("Service", Both("Status", "Starts at boot")).kept().item(),
    ]
}

page! { DIAGNOSTICS
    "Problems" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Hardware check" [
        Item::Note("Checks whether the parts of this machine have working drivers. Parts that it doesn't have are left out."),
        list(&[M::DiagnosticsHardware], lists::checked, "Nothing to check").heads("Part", Value("Result")).item(),
    ]
    "Diagnostic report" [
        run(Action::DiagnosticsCopy, "Copy a report", "Lists your hardware and any problems, without your name or addresses.", "Copy").item(),
        run(Action::DiagnosticsSave, "Save a report", "Saves the same report as a file.", "Save as")
            .file(Asks::Save("atmos-report.md")).item(),
    ]
    "Crashed programs" [
        Item::Note("Crashes in the last 30 days. Diagnose asks your coding agent for the cause. The switch is for crash notifications."),
        list(&[M::DiagnosticsCrashes, M::TweaksCrashReports], lists::crashed, "No programs crashed").find("Search programs").orders(&["Crashes", "Program", "Notify"])
            .heads("Program", Both("Crashes", "Notify")).item(),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::System), Item::Link(Hub::Tweaks)]
}

page! { CHANGES
    "Recent changes" [
        list(&[M::AtmosChanges, M::DisplaysConnected, M::AgentsInstalled, M::AppsStartup, M::AppsInstalled, M::BarWidgets, M::HooksScripts], lists::changes, "No changes yet").find("Search changes").filled("Settings you change appear here.").kept().item(),
    ]
    "Undo" [
        run(Action::AtmosReset, "Undo all changes", "Lists everything Atmos has changed, and asks before undoing it. Opens in a terminal window.", "Review").item(),
    ]
}
