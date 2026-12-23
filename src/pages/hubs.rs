//! The pages.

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

page! { HOME
    "This machine" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemHostname,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft,
    ]), Item::Draw(Drawing::Wellness, &[M::DiagnosticsProblems])]
    "Quick settings" [Item::Draw(Drawing::Quick, &[
        M::AppearanceDark, M::DisplaysNightLight, M::NotificationsDoNotDisturb, M::NetworkWifi, M::BluetoothPowered,
        M::AudioMuted, M::NetworkWifiName, M::BluetoothDevices,
    ])]
    "Favorites" [Item::Draw(Drawing::Favorites, &[])]
}

page! { MONITOR
    "Now" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemHostname,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft,
    ])]
    "Processor threads" [Item::Draw(Drawing::Threads, &[M::CpuThreadUsage, M::CpuUsage, M::CpuFrequency])]
    "Memory" [Item::Draw(Drawing::Memory, &[M::MemoryUsed, M::MemoryUsage, M::MemorySwapUsed])]
    "Over time" [
        Item::Draw(Drawing::Span, &[]),
        Item::Chart(M::CpuUsage, "Processor"),
        Item::Chart(M::SystemLoad, "Load"),
        Item::Chart(M::MemoryUsage, "Memory in use"),
        Item::Chart(M::NetworkReceived, "Received"),
        Item::Chart(M::NetworkSent, "Sent"),
        Item::Chart(M::DiskRead, "Read from disk"),
        Item::Chart(M::DiskWritten, "Written to disk"),
        Item::Chart(M::GpuUsage, "Graphics"),
        Item::Chart(M::GpuPower, "Graphics power"),
        Item::Chart(M::SensorsTemperature, "Temperatures"),
        Item::Chart(M::SensorsFans, "Fans"),
        Item::Chart(M::BatteryCharge, "Battery"),
    ]
    "Busiest programs" [list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders("Processor", "Memory").item()]
    "Sensors now" [
        list(&[M::SensorsTemperature, M::SensorsFans, M::GpuMemoryUsed], lists::sensors, "No sensors").item(),
    ]
    "History" [
        set(M::HistoryCollecting, "Collect in the background",
            "Records history while Atmos is closed. Pausing leaves a gap; open pages stay live."),
    ]
    "Related" [Item::Link(Hub::Sentinel)]
}

page! { SENTINEL
    "Needs attention" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Busiest programs" [list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders("Processor", "Memory").item()]
    "Listening for connections" [
        list(&[M::NetworkListening, M::SecurityFirewall], lists::ports, "Nothing is listening").item(),
        Item::Note("Programs that wait for others to connect. What is open to the network can be reached by other machines, unless the firewall refuses it."),
    ]
    "Related" [Item::Link(Hub::Security)]
}

page! { FAVORITES "Your pages" [Item::Draw(Drawing::Favorites, &[])] }

// Look

page! { APPEARANCE
    "Theme" [Item::Draw(Drawing::Themes, &[M::AppearanceTheme, M::AppearanceThemes])]
    "Wallpaper" [
        run(Action::AppearanceAddWallpaper, "Add a wallpaper", "A picture or a video, for the theme you use now.", "Choose")
            .file(Asks::Open(&["png", "jpg", "jpeg", "webp", "gif", "mp4", "webm"]))
            .item(),
        Item::Draw(Drawing::Wallpapers, &[M::AppearanceWallpaper, M::AppearanceWallpapers]),
    ]
    "Look" [
        set(M::AppearanceDark, "Dark mode", "Tells apps to use their dark side. The theme sets it too."),
        Item::Draw(Drawing::Accents, &[M::AppearanceAccent]),
        set(M::AppearanceIcons, "App icons", ""),
    ]
    "Type" [
        set(M::AppearanceFont, "Font", "In terminals, the bar, and menus."),
        set(M::AppearanceTextSize, "Text size", "In the bar, menus, and this window."),
    ]
    "Startup" [run(Action::SystemBootColors, "Boot and login screens", "Gives them the colors of the theme. Asks for your password.", "Apply colors").item()]
}

page! { DISPLAYS
    "Displays" [
        // The list below reads what it shows.
        Item::Draw(Drawing::Arrangement, &[]),
        list(&[M::DisplaysConnected, M::DisplaysLight], lists::displays, "No display was found").item(),
        run(Action::DisplaysIdentify, "Identify displays", "Shows each display's name on it.", "Identify").item(),
        Item::Note("A change here is taken back after 15 seconds unless you keep it, in case the screen goes dark."),
    ]
    "Light" [
        set(M::DisplaysBrightness, "Brightness", ""),
        set(M::DisplaysNightLight, "Night light", "Warms the screen to ease your eyes in the evening."),
        set(M::DisplaysNightLightTemperature, "Color temperature", "Lower is warmer."),
    ]
}

page! { WINDOWS
    "Preview" [Item::Draw(Drawing::Desktop, DESKTOP)]
    "Spacing" [
        set(M::WindowsGapsIn, "Inner gaps", "Space between windows."),
        set(M::WindowsGapsOut, "Outer gaps", "Space between windows and the screen edge."),
        set(M::WindowsBorder, "Border", "Thickness of the window outline."),
        set(M::WindowsCorners, "Corners", ""),
    ]
    "Layout and effects" [
        set(M::WindowsLayout, "Tiling", "Dwindle halves the space each time. Scrolling lines windows up in a strip."),
        set(M::WindowsAnimations, "Animations", "Move and fade windows as they open, close, and tile."),
        set(M::WindowsBlur, "Blur", "Blur what sits behind a transparent window."),
        set(M::WindowsBlurSize, "Blur strength", "How far the blur spreads."),
        set(M::WindowsShadow, "Shadows", ""),
        set(M::WindowsDimInactive, "Dim other windows", "Darken every window but the one in use."),
        set(M::WindowsInactiveOpacity, "Opacity of other windows", "100% is solid."),
    ]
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
    "Where they open" [
        list(&[M::WorkspacesRules, M::DisplaysConnected, M::WorkspacesOpen], lists::workspaces, "No workspaces").item(),
        Item::Note("The switch keeps a workspace there while it is empty."),
    ]
    "Moving between them" [
        set(M::WorkspacesSwipe, "Swipe on the touchpad", "Move to the next workspace with three fingers."),
        set(M::WorkspacesBackAndForth, "Back and forth", "Choosing the workspace you are on goes back to the last one."),
    ]
}

page! { BAR
    "Preview" [Item::Draw(Drawing::Desktop, DESKTOP)]
    "Layout" [
        set(M::BarVisible, "Show the bar", ""),
        set(M::BarPosition, "Position", ""),
        set(M::BarBackground, "Background", "How much of the wallpaper shows through."),
        set(M::BarHeight, "Height", "At the top or bottom."),
        set(M::BarWidth, "Width", "At the left or right."),
    ]
}

page! { NOTIFICATIONS
    "Banners" [
        set(M::NotificationsDoNotDisturb, "Do Not Disturb", "Holds banners back until you turn this off."),
        run(Action::NotificationsTest, "Send a test banner", "Shows where banners land.", "Send").item(),
        run(Action::NotificationsClear, "Clear all banners", "Dismisses every one on the screen.", "Clear").item(),
    ]
}

page! { PROFILES
    "Saved" [
        run(Action::ProfilesSave, "Save the current settings", "Look, windows, bar, input, idle, and default apps, as they are now.", "Save")
            .fields(&[Field::new("name", "Name")]).item(),
        list(&[M::ProfilesSaved], lists::profiles, "No profiles yet").item(),
        Item::Note("A profile leaves out what needs your password, such as the firewall."),
    ]
}

// Input

page! { INPUT
    "Pointer" [
        set(M::InputSensitivity, "Speed", "Zero is the default."),
        set(M::InputAcceleration, "Acceleration", "Flat moves the pointer the same however fast your hand is."),
        set(M::InputNaturalScroll, "Natural scrolling", "Content moves with your fingers, the way a phone does."),
        set(M::InputScrollFactor, "Scroll distance", ""),
        set(M::InputLeftHanded, "Left-handed", "Swaps the left and right buttons. That goes back unless you keep it."),
    ]
    "Touchpad" [
        set(M::InputTouchpadNaturalScroll, "Natural scrolling on the touchpad", ""),
        set(M::InputTapToClick, "Tap to click", "A light tap counts as a click."),
        set(M::InputDisableWhileTyping, "Ignore while typing", ""),
        set(M::InputTouchpadScrollFactor, "Scroll distance on the touchpad", ""),
    ]
    "Keyboard" [
        set(M::InputLayout, "Layout", "A new one goes back unless you keep it."),
        set(M::InputCapsLock, "Caps Lock key", ""),
        set(M::InputRepeatDelay, "Repeat delay", "How long to hold a key before it repeats."),
        set(M::InputRepeatRate, "Repeat rate", "How often a held key repeats."),
        set(M::InputNumlock, "Num Lock at start", ""),
    ]
    "Connected" [list(&[M::InputDevices], lists::devices, "No devices").item()]
}

page! { KEYBINDINGS
    "Shortcuts in Atmos" [list(&[], lists::own_shortcuts, "").item()]
    "Desktop shortcuts" [list(&[M::KeysShortcuts], lists::shortcuts, "No shortcuts").find("Search shortcuts").item()]
}

page! { ACCESSIBILITY
    "Vision and motion" [
        set(M::AccessibilityReduceMotion, "Reduce motion", "Windows and controls change without moving."),
        set(M::AccessibilityHighContrast, "High contrast", "Stronger text, borders, and outlines in apps that offer it."),
        set(M::AccessibilityCursorSize, "Cursor size", ""),
        set(M::AccessibilityZoom, "Zoom", "Enlarges the screen around the pointer."),
    ]
    "Related" [Item::Link(Hub::Appearance), Item::Link(Hub::Input)]
}

// Device

page! { SOUND
    "Output" [
        set(M::AudioOutput, "Play on", ""),
        set(M::AudioVolume, "Volume", ""),
        set(M::AudioMuted, "Mute", ""),
        run(Action::AudioTest, "Test the sound", "A tone on the left, then one on the right.", "Play").item(),
    ]
    "Microphone" [
        set(M::AudioInput, "Record from", ""),
        set(M::AudioMicrophoneVolume, "Microphone volume", ""),
        set(M::AudioMicrophoneMuted, "Mute microphone", ""),
        run(Action::AudioTestMicrophone, "Test the microphone", "Speak for 3 seconds, then listen. It isn't kept.", "Record").item(),
    ]
}

page! { CAPTURE
    "Screenshot" [
        run(Action::CaptureScreenshot, "Part of the screen", "Drag over it, or press a window.", "Take")
            .args(&[("area", Arg::Text("smart"))]).item(),
        run(Action::CaptureScreenshot, "The whole screen", "The one this window is on.", "Take").args(&[("area", Arg::Text("fullscreen"))]).item(),
        set(M::CaptureScreenshotFolder, "Save screenshots in", ""),
        set(M::CaptureScreenshotFormat, "Screenshot format", "Other than PNG is converted right after, and the PNG is deleted a minute later."),
    ]
    "Recording" [
        run(Action::CaptureRecord, "Record part of the screen", "With sound.", "Record")
            .args(&[("sound", Arg::Flag(true)), ("fullscreen", Arg::Flag(false))]).item(),
        run(Action::CaptureRecord, "Record the whole screen", "The one this window is on, with sound.", "Record")
            .args(&[("sound", Arg::Flag(true)), ("fullscreen", Arg::Flag(true))]).item(),
        with(M::CaptureRecording, "Recording now", "", &[
            (While::Is(true), run(Action::CaptureStop, "Stop recording", "", "Stop")),
        ]),
        set(M::CaptureRecordingFolder, "Save recordings in", ""),
        set(M::CaptureRecordingFormat, "Recording format", "Other than MP4 is converted afterwards. A GIF has no sound, so then the MP4 stays too."),
    ]
}

page! { HARDWARE
    "" [Item::Draw(Drawing::Machine, &[M::HardwareForm, M::HardwareModel, M::SystemKernel, M::SystemHostname])]
    "Machine" [
        set(M::HardwareProcessor, "Processor", ""),
        set(M::HardwareThreads, "Cores", ""),
        set(M::MemoryTotal, "Memory", ""),
        set(M::HardwareMainboard, "Mainboard", ""),
        set(M::HardwareBios, "Firmware", ""),
    ]
    "Graphics" [list(&[M::HardwareGraphics], lists::graphics, "No graphics card").item()]
    "Memory modules" [list(&[M::HardwareMemory], lists::memory, "No modules were reported").item()]
    "Related" [Item::Link(Hub::Drivers), Item::Link(Hub::Disks), Item::Link(Hub::Monitor)]
}

page! { DRIVERS
    "Graphics" [list(&[M::HardwareGraphics], lists::graphics_drivers, "No graphics card").item()]
    "Firmware" [
        run(Action::DriversUpdateFirmware, "Update firmware", "Runs in a window of its own.", "Update").item(),
        list(&[M::DriversFirmware], lists::firmware, "Nothing here can be updated by Linux").item(),
    ]
}

page! { DISKS
    "Space" [list(&[M::DisksMounted], lists::mounts, "Nothing is mounted").item()]
    "Drives" [list(&[M::DisksDrives], lists::drives, "No drives").item()]
    "Traffic" [set(M::DiskRead, "Reading", ""), set(M::DiskWritten, "Writing", "")]
    "Related" [Item::Link(Hub::Monitor)]
}

page! { NETWORK
    "Wi-Fi" [
        set(M::NetworkWifi, "Wi-Fi", ""),
        run(Action::NetworkWifiScan, "Look for networks", "Networks come and go.", "Scan").item(),
        list(&[M::NetworkWifiNetworks], lists::wifi, "No networks nearby").item(),
        run(Action::NetworkWifiJoin, "Join another network", "One that hides its name.", "Join")
            .fields(&[Field::new("name", "Name"), Field::new("password", "Password").secret().optional()]).item(),
    ]
    "Connection" [
        list(&[M::NetworkInterfaces], lists::interfaces, "No network adapters").item(),
        set(M::NetworkAddress, "Address", ""),
        set(M::NetworkGateway, "Router", ""),
        set(M::NetworkReceived, "Receiving", ""),
        set(M::NetworkSent, "Sending", ""),
    ]
    "Names" [
        set(M::NetworkDns, "DNS provider", "Who turns names into addresses. Asks for your password."),
        set(M::NetworkDnsServers, "Servers in use", ""),
    ]
    "VPN" [list(&[M::NetworkVpns], lists::vpns, "No VPN is set up").item()]
    "Speed" [run(Action::NetworkSpeedTest, "Speed test", "Downloads and uploads for a few seconds.", "Start").item()]
    "Related" [Item::Link(Hub::Bluetooth), Item::Link(Hub::Security)]
}

page! { BLUETOOTH
    "Adapter" [set(M::BluetoothPowered, "Bluetooth", "")]
    "Your devices" [list(&[M::BluetoothDevices], lists::paired, "No paired devices").item()]
    "Nearby" [
        run(Action::BluetoothScan, "Look for devices", "Put the device in pairing mode first.", "Scan").item(),
        list(&[M::BluetoothNearby], lists::nearby, "Nothing new nearby").item(),
    ]
}

/// What to know before a session ends.
const CLOSES: &str = "Your programs are closed first. What they haven't saved may be lost.";

page! { POWER
    "Profile" [set(M::PowerProfile, "Power profile", "")]
    "Battery" [
        set(M::BatteryCharge, "Charge", ""),
        set(M::BatteryState, "State", ""),
        set(M::BatteryTimeLeft, "Time left", ""),
        set(M::BatteryChargeLimit, "Limit charging", "Stops short of full, which makes the battery last more years."),
    ]
    "Now" [
        run(Action::PowerLock, "Lock", "Your programs keep running.", "Lock").item(),
        run(Action::PowerSuspend, "Suspend", "Your programs stay open, and the machine uses very little power.", "Suspend").item(),
        run(Action::PowerLogOut, "Log out", "Closes your programs. The machine stays on.", "Log out").confirm(CLOSES).item(),
        run(Action::PowerRestart, "Restart", "Closes your programs, and starts the machine again.", "Restart").confirm(CLOSES).item(),
        run(Action::PowerShutDown, "Shut down", "Closes your programs, and turns the machine off.", "Shut down").confirm(CLOSES).item(),
    ]
    "Related" [Item::Link(Hub::Idle)]
}

page! { IDLE
    "When nobody is here" [
        set(M::IdleStayAwake, "Stay awake", "Nothing below happens while this is on."),
        set(M::IdleDim, "Dim the screen after", "It is as bright as before once you are back."),
        set(M::IdleScreensaverEnabled, "Screensaver", ""),
        set(M::IdleScreensaver, "Start the screensaver after", "Counted from the last key or movement."),
        set(M::IdleLock, "Lock after", ""),
        set(M::IdleSuspend, "Suspend after", "Not while a program keeps the machine awake, such as a video or an update."),
    ]
    "System menu" [set(M::IdleSuspendInMenu, "Offer Suspend", "Shows it in Omarchy's system menu.")]
}

// Apps

page! { DEFAULTS
    "Open with" [
        set(M::DefaultsBrowser, "Browser", ""),
        set(M::DefaultsTerminal, "Terminal", ""),
        set(M::DefaultsEditor, "Editor", ""),
        set(M::DefaultsAgent, "Coding agent", ""),
        Item::Note("Only what is installed is offered."),
    ]
    "Related" [Item::Link(Hub::Applications)]
}

page! { AGENTIC
    "Agents on this machine" [
        list(&[M::AgentsInstalled], lists::agents, "No coding agents are installed").item(),
        Item::Note("A connected agent can read what these pages show and change the look, sound, input, and windows. It can't see environment variables, or touch security, accounts, or the kernel. They talk to an MCP server, which `atmos mcp` starts."),
    ]
    "Related" [Item::Link(Hub::Changes), Item::Link(Hub::Defaults)]
}

page! { APPLICATIONS
    "Start at login" [list(&[M::AppsStartup], lists::startup, "Nothing starts at login").item()]
    "Installed" [list(&[M::AppsInstalled], lists::apps, "No apps").find("Search apps").item()]
}

page! { SOFTWARE
    "Updates" [
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package, in a window of its own.", "Update").item(),
        list(&[M::SoftwareUpdates], lists::updates, "Everything is up to date").well().find("Search updates").item(),
    ]
    "Installed" [
        run(Action::SoftwareAdd, "Install something", "Opens Omarchy's package search.", "Browse").item(),
        list(&[M::SoftwarePackages], lists::packages, "No packages").find("Search packages").orders("Name", "Size").long().item(),
    ]
}

page! { HOOKS
    "Scripts" [
        list(&[M::HooksScripts], lists::hooks, "No scripts").find("Search scripts").item(),
        Item::Note("Omarchy runs these when their event happens. They are in `~/.config/omarchy/hooks`."),
    ]
}

page! { ENVIRONMENT
    "Variables" [
        run(Action::EnvironmentSet, "Add a variable", "Programs opened from now on have it. Yours come first in the list.", "Add")
            .fields(&[Field::new("name", "Name"), Field::new("value", "Value")]).item(),
        list(&[M::EnvironmentVariables], lists::variables, "No variables").find("Search variables").item(),
    ]
}

// Admin

page! { SYSTEM
    "Identity" [
        set(M::SystemHostname, "Hostname", "What other machines call this one. Asks for your password."),
        set(M::SystemOmarchy, "Omarchy", ""),
        set(M::SystemChannel, "Channel", ""),
        set(M::SystemKernel, "Kernel", ""),
        set(M::SystemUptime, "Running for", ""),
    ]
    "Time and region" [
        set(M::SystemTimezone, "Time zone", "Asks for your password."),
        set(M::SystemNetworkTime, "Set the clock from the internet", "Asks for your password."),
        set(M::SystemFormats, "Dates and numbers", ""),
    ]
    "Updates" [
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package, in a window of its own.", "Update").item(),
        set(M::SystemAutomaticUpdates, "Update automatically", "At night, or later if the machine was off, after a snapshot. Asks for your password now, and not again."),
        set(M::SystemUpdateReminder, "Tell me about updates", "Looks once a day."),
        with(M::SystemRestartNeeded, "Restart needed", "", &[
            (While::Says("Yes, the kernel was updated"), run(Action::PowerRestart, "Restart now", "", "Restart")
                .confirm(CLOSES)),
        ]),
        run(Action::SystemSnapshot, "Snapshot", "Keeps the system as it is now, to start from when an update goes wrong.", "Take").item(),
    ]
    "Related" [Item::Link(Hub::Software), Item::Link(Hub::Hardware), Item::Link(Hub::Diagnostics)]
}

page! { TWEAKS
    "Memory" [
        set(M::TweaksSwappiness, "Swappiness", "How readily memory moves to swap. Lower keeps programs in memory."),
        set(M::TweaksCachePressure, "Cache pressure", "How readily the cache of file names is dropped. 100 is the default."),
        set(M::TweaksDirtyBackground, "Start writing at", "How much of memory may wait for the disk before writing begins."),
        set(M::TweaksDirtyRatio, "Hold programs at", "How much may wait before programs have to."),
    ]
    "System" [
        set(M::TweaksFileWatches, "File watches", "How many files programs such as editors may watch."),
        set(M::TweaksTrim, "Weekly TRIM", "Tells SSDs which space is free, which keeps them fast."),
        set(M::TweaksCrashReports, "Tell me about crashes", ""),
        Item::Note("Every setting on this page asks for your password, except the one about crashes."),
    ]
}

page! { OMAFILE
    "Your settings in a file" [
        run(Action::OmafileSave, "Save to a file", "Writes your settings as Markdown, which you can read, keep, and share.", "Save as")
            .file(Asks::Save("omafile.md")).item(),
        run(Action::OmafileUse, "Use a file", "Changes your settings to the ones in it.", "Choose")
            .file(Asks::Open(&["md"])).item(),
        Item::Note("The file has no passwords, and nothing in it can change what needs one."),
    ]
    "Related" [Item::Link(Hub::Profiles), Item::Link(Hub::Changes)]
}

page! { ACCOUNTS
    "You" [
        set(M::AccountsFullName, "Full name", "Asks for your password."),
        set(M::AccountsUser, "User", ""),
        with(M::AccountsPicture, "Picture", "Shown where you sign in.", &[
            (While::Always, run(Action::AccountsSetPicture, "Change the picture", "", "Choose")
                .file(Asks::Open(&["png", "jpg", "jpeg", "webp"]))),
        ]),
        run(Action::AccountsPassword, "Password", "Changed in a terminal, so Atmos never sees it.", "Change").item(),
        set(M::AccountsGroups, "Groups", "What you may use."),
    ]
    "Related" [Item::Link(Hub::Security)]
}

page! { SECURITY
    "From the network" [
        set(M::SecurityFirewall, "Firewall", "Refuses connections you have not allowed. Asks for your password."),
        set(M::SecuritySshServer, "SSH server", "Lets other machines sign in to this one. Asks for your password."),
        run(Action::SecuritySetUpSsh, "Set up SSH", "Chooses who may sign in, in a window of its own.", "Set up").item(),
    ]
    "Signing in" [
        with(M::SecurityFingerprint, "Fingerprint", "In place of your password.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpFingerprint, "Set up a fingerprint", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveFingerprint, "Remove the fingerprint", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
        with(M::SecurityKey, "Security key", "In place of your password.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpKey, "Set up a security key", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveKey, "Remove the security key", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
    ]
    "Admin rights" [
        with(M::SecurityPasswordlessSudo, "Skip the password", "For 15 minutes, for every program you run.", &[
            (While::Is(false), run(Action::SecurityPasswordlessMinutes, "Allow skipping the password", "", "Allow")
                .confirm("Until it ends, any program you run can change the whole system without asking.")),
        ]),
    ]
    "Related" [Item::Link(Hub::Sentinel)]
}

page! { SERVICES
    "Yours" [
        Item::Note("Services that are switched on start when you sign in."),
        list(&[M::ServicesUser], lists::user_services, "No services").find("Search your services").item(),
    ]
    "The system's" [
        Item::Note("Switched on, these start with the machine. Changes ask for your password."),
        list(&[M::ServicesSystem], lists::system_services, "No services").find("Search system services").item(),
    ]
}

page! { DIAGNOSTICS
    "Problems" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Report" [
        run(Action::DiagnosticsCopy, "Copy a report", "What this machine is and what is wrong, without your name or addresses.", "Copy").item(),
        run(Action::DiagnosticsSave, "Save a report", "The same, as a file.", "Save as")
            .file(Asks::Save("atmos-report.md")).item(),
    ]
    "Related" [Item::Link(Hub::System), Item::Link(Hub::Sentinel)]
}

page! { CHANGES
    "Latest" [
        list(&[M::AtmosChanges, M::DisplaysConnected, M::AgentsInstalled, M::AppsStartup, M::AppsInstalled, M::HooksScripts], lists::changes, "Nothing has been changed yet").find("Search changes").item(),
    ]
    "All at once" [
        run(Action::AtmosReset, "Take back everything", "A window lists what Atmos has changed, and asks first.", "Review").item(),
    ]
}
