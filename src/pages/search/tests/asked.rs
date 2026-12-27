//! What people ask for leads to the setting.

use super::super::index::plain;
use super::super::query::joined;
use super::super::settings::find;
use super::first;
use crate::hub::Hub;
use std::collections::BTreeSet;

#[test]
fn what_is_asked_to_be_done_leads_to_the_setting() {
    for (query, hub, label) in [
        ("change password", Hub::Accounts, "Password"),
        ("change theme", Hub::Appearance, "Theme"),
        ("set wallpaper", Hub::Appearance, "Wallpaper"),
        ("background intros", Hub::Appearance, "Play intro videos"),
        ("animated wallpaper", Hub::Appearance, "Play intro videos"),
        ("change resolution", Hub::Displays, "Resolution"),
        ("disable firewall", Hub::Security, "Firewall"),
        ("turn off animations", Hub::Windows, "Animations"),
        ("auto lock", Hub::Idle, "Lock the screen after"),
        ("bigger cursor", Hub::Accessibility, "Cursor size"),
        ("screen saver", Hub::Idle, "Screensaver"),
        ("take screenshot", Hub::Capture, "Capture"),
        ("print screen", Hub::Capture, "Capture"),
        ("dual monitor", Hub::Displays, "Displays"),
        ("app store", Hub::Software, "Software"),
        ("free memory", Hub::Monitor, "Memory in use"),
        ("two finger scroll", Hub::Input, "Scroll distance on the touchpad"),
        ("accent letters", Hub::Input, "Caps Lock key"),
        ("mouse battery", Hub::Bluetooth, "Paired devices"),
        ("port in use", Hub::Sentinel, "Open ports"),
        ("run command on theme change", Hub::Hooks, "Add a script"),
        ("redshift", Hub::Displays, "Night light"),
        ("beta", Hub::System, "Update channel"),
        ("model", Hub::Hardware, "Hardware"),
    ] {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    // The setting that is called all of it comes before the others beside it.
    let settings = |query| find(query).into_iter().find(|f| f.key.is_some()).map(|f| f.label);
    assert_eq!(settings("window border"), Some("Border"));
    assert_eq!(settings("bar position"), Some("Position"));
    // "Add" alone leads nowhere, and is no address.
    assert!(find("add printer").is_empty());
}

#[test]
fn a_question_leads_to_its_answer() {
    for (query, hub, label) in [
        ("what is my ip", Hub::Network, "IP address"),
        ("why does my screen turn off", Hub::Idle, "Lock the screen after"),
        ("why is my fan so loud", Hub::Monitor, "Fans"),
        ("how much ram", Hub::Monitor, "Memory in use"),
        ("is my firewall on", Hub::Security, "Firewall"),
        ("my mic is muted", Hub::Sound, "Mute microphone"),
        ("how do I change my wallpaper", Hub::Appearance, "Wallpaper"),
        ("everything is tiny", Hub::Appearance, "Text size"),
        ("light theme", Hub::Appearance, "Theme"),
        ("dark theme", Hub::Appearance, "Theme"),
        ("dark", Hub::Appearance, "Dark mode"),
        ("dark mode", Hub::Appearance, "Dark mode"),
        // Not the button that does the opposite.
        ("never sleep", Hub::Idle, "Stay awake"),
        ("don't sleep", Hub::Idle, "Stay awake"),
        ("slow mouse", Hub::Input, "Pointer speed"),
        ("mouse wheel too fast", Hub::Input, "Scroll distance"),
        ("overheating", Hub::Monitor, "Temperatures"),
        ("daylight saving", Hub::System, "Time zone"),
        ("restore settings", Hub::Omafile, "Load settings from a file"),
        ("internet slow", Hub::Network, "Speed test"),
        ("screen upside down", Hub::Displays, "Rotation"),
        ("lock now", Hub::Power, "Lock"),
        ("remove program", Hub::Applications, "Installed apps"),
        // What is wrong, for who doesn't know what it comes from.
        ("screen won't lock", Hub::Idle, "Stay awake"),
        ("computer won't sleep", Hub::Idle, "Stay awake"),
        ("nobody can hear me", Hub::Sound, "Mute microphone"),
        ("can't hear anything", Hub::Sound, "Test the sound"),
        ("notifications not showing", Hub::Notifications, "Do Not Disturb"),
        ("yellow screen", Hub::Displays, "Night light"),
        ("screen tearing", Hub::Displays, "Refresh rate"),
        ("blurry", Hub::Displays, "Scale"),
        ("bar missing", Hub::Bar, "Show the bar"),
        ("dock missing", Hub::Bar, "Show the dock"),
        ("wrong keyboard", Hub::Input, "Keyboard layout"),
        ("scrolling backwards", Hub::Input, "Natural scrolling"),
        ("app opens by itself", Hub::Applications, "Startup apps"),
        ("app won't close", Hub::Monitor, "Busiest programs"),
        ("recording no sound", Hub::Capture, "Recording sound"),
        ("headphones won't connect", Hub::Bluetooth, "Bluetooth"),
    ] {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    assert!(find("dark themes").iter().any(|found| found.key.as_deref() == Some("themes")));
}

#[test]
fn search_knows_what_people_ask_for() {
    for (query, hub, label) in [
        ("slow", Hub::Sentinel, "Busiest programs"),
        ("rebind", Hub::Keybindings, "Keybindings"),
        ("first day of the week", Hub::Bar, "First day of the week"),
        ("week starts", Hub::System, "Date and number format"),
        ("sync settings", Hub::Omafile, "Save settings to a file"),
        ("tray icons", Hub::Bar, "Widgets on the bar"),
        ("multitasking", Hub::Workspaces, "Workspaces"),
        ("floating", Hub::Windows, "Tiling layout"),
        ("dock", Hub::Bar, "Show the dock"),
        ("clock", Hub::Bar, "Clock format"),
        ("24-hour", Hub::Bar, "Clock format"),
        ("plugins", Hub::Bar, "Bar"),
        ("widgets", Hub::Bar, "Widgets on the bar"),
        ("tui", Hub::Applications, "Add a terminal app"),
        ("pin app", Hub::Bar, "Apps in the dock"),
        ("currency", Hub::System, "Date and number format"),
        ("paper size", Hub::System, "Date and number format"),
        ("metric", Hub::System, "Date and number format"),
        ("a4", Hub::System, "Date and number format"),
        ("decimal comma", Hub::System, "Date and number format"),
        ("week starts", Hub::System, "Date and number format"),
        ("ultrawide", Hub::Windows, "Keep a single window square"),
        ("window ratio", Hub::Windows, "Keep a single window square"),
        ("mac address", Hub::Network, "Network adapters"),
        ("problems", Hub::Sentinel, "Needs attention"),
        ("crash", Hub::Sentinel, "Needs attention"),
        ("health", Hub::Sentinel, "Needs attention"),
        ("about", Hub::Hardware, "Hardware"),
        ("jpg", Hub::Capture, "Screenshot format"),
        ("webm", Hub::Capture, "Recording format"),
        ("test speakers", Hub::Sound, "Test the sound"),
        ("no sound", Hub::Sound, "Test the sound"),
        ("sound not working", Hub::Sound, "Restart audio"),
        ("pipewire", Hub::Sound, "Restart audio"),
        ("restart shell", Hub::Bar, "Restart the bar and dock"),
        ("bar frozen", Hub::Bar, "Restart the bar and dock"),
        ("bar missing", Hub::Bar, "Restart the bar and dock"),
        ("restart", Hub::Power, "Restart"),
        ("mic test", Hub::Sound, "Test the microphone"),
        ("factory reset", Hub::Changes, "Undo all changes"),
        ("undo", Hub::Changes, "Undo all changes"),
        ("bar bottom", Hub::Bar, "Position"),
        ("screen brightness", Hub::Displays, "Brightness"),
        ("brightness", Hub::Displays, "Brightness"),
        ("resolution", Hub::Displays, "Resolution"),
        ("refresh rate", Hub::Displays, "Refresh rate"),
        ("display scaling", Hub::Displays, "Scale"),
        ("rotate screen", Hub::Displays, "Rotation"),
        ("scroll speed", Hub::Input, "Scroll distance"),
        ("typing speed", Hub::Input, "Repeat rate"),
        ("right click", Hub::Input, "Left-handed mouse"),
        ("louder", Hub::Sound, "Volume"),
        ("quiet", Hub::Sound, "Volume"),
        ("border width", Hub::Windows, "Border"),
        ("folder", Hub::Capture, "Save screenshots in"),
        ("remove app", Hub::Applications, "Installed apps"),
        ("disable animations", Hub::Windows, "Animations"),
        ("can't hear anything", Hub::Sound, "Test the sound"),
        ("running programs", Hub::Sentinel, "Busiest programs"),
        ("update notifications", Hub::System, "Notify me about updates"),
        ("battery life", Hub::Power, "Power profile"),
    ] {
        let found: Vec<_> = find(query).into_iter().map(|f| (f.hub, f.label)).collect();
        assert!(found.contains(&(hub, label)), "{query}: {found:?}");
    }
}

#[test]
fn search_puts_what_people_ask_for_first() {
    for (query, hub, label) in [
        ("ai", Hub::Agentic, "Agentic"),
        ("virtual desktops", Hub::Workspaces, "Workspaces"),
        ("passkey", Hub::Security, "Security key"),
        ("proxy", Hub::Environment, "Environment variables"),
        ("open with", Hub::Defaults, "Defaults"),
        ("multiple monitors", Hub::Displays, "Displays"),
        ("turn off screen", Hub::Idle, "Lock the screen after"),
        ("turn off", Hub::Power, "Shut down"),
        ("apps", Hub::Applications, "Applications"),
        ("default apps", Hub::Defaults, "Defaults"),
        ("144hz", Hub::Displays, "Refresh rate"),
        ("root", Hub::Security, "Skip password prompts"),
        // What says nothing about what is looked for.
        ("theme settings", Hub::Appearance, "Theme"),
        ("wifi settings", Hub::Network, "Network"),
        ("window manager", Hub::Windows, "Windows"),
        ("network manager", Hub::Network, "Network"),
        ("package manager", Hub::Software, "Software"),
        ("task manager", Hub::Monitor, "Busiest programs"),
        ("set default apps", Hub::Defaults, "Defaults"),
        ("crash report", Hub::Tweaks, "Notify me about crashes"),
        ("core dump", Hub::Tweaks, "Notify me about crashes"),
        ("inotify", Hub::Tweaks, "File watch limit"),
        ("open links", Hub::Defaults, "Browser"),
        ("screen flicker", Hub::Displays, "Refresh rate"),
        ("charge to 80", Hub::Power, "Limit charging"),
        ("clean up", Hub::Disks, "Disk usage"),
        ("copy settings to new laptop", Hub::Omafile, "Save settings to a file"),
        ("hdmi sound", Hub::Sound, "Output device"),
        ("sunset", Hub::Displays, "Night light"),
        ("presentation mode", Hub::Idle, "Stay awake"),
        ("what did i change", Hub::Changes, "Changes"),
    ] {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    // The apps first, and not what the kernel's defaults are.
    let default = find("default");
    assert!(default[..5].iter().all(|f| f.hub == Hub::Defaults), "{default:?}");
    assert!(default.iter().all(|f| f.hub != Hub::Tweaks), "{default:?}");
    // Four letters in the middle of a word are chance.
    assert!(find("lid").is_empty() && find("ping").is_empty());
    let labels = |query| find(query).into_iter().map(|f| f.label).collect::<Vec<_>>();
    assert_eq!(labels("sound settings"), labels("sound"));
    assert!(labels("save settings").contains(&"Save settings to a file"));
    // The page about the machine, not the first setting that tells about something.
    assert_eq!(first("about"), Some((Hub::Hardware, "Hardware")));
}

/// Of several that a word finds alike, the one that is mostly called so comes first.
#[test]
fn what_a_word_mostly_means_comes_first() {
    for (query, hub, label) in [
        ("time", Hub::System, "System"),
        ("timer", Hub::Notifications, "Add a reminder"),
        ("set a timer", Hub::Notifications, "Add a reminder"),
        ("version", Hub::System, "Omarchy version"),
        ("reset", Hub::Changes, "Reset"),
        ("encrypted", Hub::Security, "System drive encryption"),
        ("transparent", Hub::Windows, "Window transparency"),
        ("speakers", Hub::Sound, "Sound"),
        ("backup", Hub::System, "Create a snapshot"),
        ("loud", Hub::Sound, "Volume"),
        ("laptop gets hot", Hub::Monitor, "Monitor"),
        ("change my name", Hub::Accounts, "Full name"),
        ("change user name", Hub::Accounts, "Username"),
        ("password too often", Hub::Security, "Skip password prompts"),
        ("device manager", Hub::Hardware, "Hardware"),
        ("which programs are listening", Hub::Sentinel, "Open ports"),
        ("changelog", Hub::System, "Update channel"),
        ("padding", Hub::Windows, "Inner gaps"),
        ("macro", Hub::Keybindings, "Add a shortcut"),
    ] {
        let first = find(query).into_iter().next().map(|found| (found.hub, found.label));
        assert_eq!(first, Some((hub, label)), "{query}");
    }
    let labels = |query| find(query).into_iter().map(|f| f.label).collect::<Vec<_>>();
    assert_eq!(labels("time")[..2], ["System", "Time zone"]);
    // Two words in a row are one, but not where that begins another word by chance.
    assert!(!labels("timer").contains(&"Time remaining"));
    assert_eq!(labels("paste"), ["Paste with the middle button", "Clipboard history"]);
    assert_eq!(labels("darkmode")[0], "Dark mode");
    // "Gets" says nothing.
    assert_eq!(labels("laptop gets hot"), labels("hot"));
}

/// The key is chosen in one place, and what it types is listed in another.
#[test]
fn both_halves_of_the_compose_key_are_found() {
    for query in ["compose key", "euro sign", "umlauts", "accents", "special characters"] {
        let labels: Vec<_> = find(query).iter().map(|found| found.label).collect();
        assert!(labels.contains(&"Caps Lock key") && labels.contains(&"Compose sequences"), "{query}: {labels:?}");
    }
}

#[test]
fn search_understands_whole_phrases() {
    for (query, hub, label) in [
        ("disk full", Hub::Disks, "Disks"),
        ("battery saver", Hub::Power, "Power profile"),
        ("what is using memory", Hub::Monitor, "Busiest programs"),
        ("microphone not working", Hub::Sound, "Microphone volume"),
        ("mouse too fast", Hub::Input, "Pointer speed"),
        ("keep screen on", Hub::Idle, "Stay awake"),
        ("stop screen from turning off", Hub::Idle, "Stay awake"),
        ("screen turns off", Hub::Idle, "Lock the screen after"),
        ("change my password", Hub::Accounts, "Password"),
        ("change time", Hub::System, "Time zone"),
        ("log off", Hub::Power, "Log out"),
        ("move the bar", Hub::Bar, "Position"),
        ("remove a widget", Hub::Bar, "Widgets on the bar"),
        ("reorder the dock", Hub::Bar, "Apps in the dock"),
        ("remove the theme", Hub::Appearance, "Theme"),
        ("delete wallpaper", Hub::Appearance, "Wallpaper"),
        ("delete script", Hub::Hooks, "Hook scripts"),
        ("delete shortcut", Hub::Keybindings, "Desktop shortcuts"),
        ("delete profile", Hub::Profiles, "Saved profiles"),
        ("cancel reminder", Hub::Notifications, "Reminders"),
        ("forget wifi", Hub::Network, "Wi-Fi"),
        ("show qr code", Hub::Network, "Wi-Fi"),
        ("share wifi", Hub::Network, "Wi-Fi"),
        ("disconnect vpn", Hub::Network, "VPN"),
        ("unpair", Hub::Bluetooth, "Paired devices"),
        ("edit variable", Hub::Environment, "Environment variables"),
        ("disable startup app", Hub::Applications, "Startup apps"),
        ("pin app", Hub::Bar, "Apps in the dock"),
        ("pin page", Hub::Favorites, "Favorites"),
        ("check for updates", Hub::Software, "Check for updates"),
        ("refresh updates", Hub::Software, "Check for updates"),
        ("force quit", Hub::Monitor, "Busiest programs"),
        ("take a snapshot", Hub::System, "Create a snapshot"),
        ("updates", Hub::Software, "Updates"),
    ] {
        assert_eq!(first(query), Some((hub, label)), "{query}: {:?}", find(query));
    }
}

#[test]
fn search_knows_what_people_call_things() {
    for (query, hub, label) in [
        ("wifi", Hub::Network, "Network"),
        ("timezone", Hub::System, "Time zone"),
        ("cpu", Hub::Monitor, "Processor usage"),
        ("load average", Hub::Monitor, "System load"),
        ("font size", Hub::Appearance, "Text size"),
        ("shortcuts", Hub::Keybindings, "Keybindings"),
        ("default browser", Hub::Defaults, "Browser"),
        ("accent", Hub::Appearance, "Accent color"),
        ("background", Hub::Appearance, "Appearance"),
        ("help", Hub::Diagnostics, "Diagnostics"),
        ("projector", Hub::Displays, "Displays"),
        ("flatpak", Hub::Software, "Software"),
        ("gtk", Hub::Appearance, "Accent color"),
        ("compose", Hub::Input, "Compose sequences"),
        ("ctrl", Hub::Input, "Caps Lock key"),
        ("tailscale", Hub::Network, "VPN"),
        ("currency", Hub::System, "Date and number format"),
        ("language", Hub::System, "Language"),
        ("disk speed test", Hub::Disks, "Drive speed test"),
        ("benchmark", Hub::Disks, "Drive speed test"),
        ("speed test", Hub::Network, "Speed test"),
        ("rollback", Hub::System, "Restore a snapshot"),
        ("snapshot", Hub::System, "Create a snapshot"),
        ("2fa", Hub::Security, "Security key"),
        ("sensitivity", Hub::Input, "Pointer speed"),
        ("trackpad speed", Hub::Input, "Scroll distance on the touchpad"),
        ("user picture", Hub::Accounts, "Picture"),
        ("new password", Hub::Accounts, "Password"),
        ("stop program", Hub::Monitor, "Busiest programs"),
        ("delete app", Hub::Applications, "Installed apps"),
        ("disk usage", Hub::Disks, "Disk usage"),
        ("free up space", Hub::Disks, "Disk usage"),
        ("what takes up space", Hub::Disks, "Disk usage"),
        ("biggest files", Hub::Disks, "Disk usage"),
        ("smart", Hub::Disks, "Drives"),
        ("color scheme", Hub::Appearance, "Theme"),
        ("icon theme", Hub::Appearance, "App icons"),
        ("bar transparent", Hub::Bar, "Background"),
        ("save location", Hub::Capture, "Save screenshots in"),
        ("touch id", Hub::Security, "Fingerprint"),
        ("uninstall", Hub::Applications, "Applications"),
        ("sshd", Hub::Security, "SSH server"),
        ("remote login", Hub::Security, "SSH server"),
        ("sign in remotely", Hub::Security, "SSH sign-in command"),
        ("ssh command", Hub::Security, "SSH sign-in command"),
        ("ssh keys", Hub::Security, "SSH sign-in method"),
        ("authorized_keys", Hub::Security, "SSH sign-in method"),
        ("rename", Hub::System, "Hostname"),
        ("move to new computer", Hub::Omafile, "Save settings to a file"),
        ("alerts", Hub::Notifications, "Notifications"),
        // The page and what is on it.
        ("sound volume", Hub::Sound, "Sound"),
        ("input speed", Hub::Input, "Pointer speed"),
        // A slip of the finger.
        ("voluem", Hub::Sound, "Sound"),
        ("blutooth", Hub::Bluetooth, "Bluetooth"),
        ("brigtness", Hub::Displays, "Displays"),
    ] {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    // What is for touchpads is so by either name.
    let of = |query| find(query).into_iter().map(|f| f.label).collect::<BTreeSet<_>>();
    assert!(of("trackpad").is_superset(&of("touchpad")), "{:?}", of("trackpad"));
    // One word with a sign in it, and two words with one between them.
    let labels = |query| find(query).into_iter().map(|f| f.label).collect::<Vec<_>>();
    assert_eq!(labels("wi-fi"), labels("wifi"));
    assert!(!labels("wi-fi").contains(&"Update firmware"));
    // Also in two, and before all of it is there.
    assert_eq!(labels("wi fi"), labels("wifi"));
    assert_eq!(labels("wi f"), labels("wif"));
    assert_eq!(labels("wi fi network"), labels("wifi network"));
    assert_eq!(joined(&plain("do not set up a pc")), ["donot", "setup", "a", "pc"]);
    assert_eq!(first("do not disturb"), Some((Hub::Notifications, "Notifications")));
    assert_eq!(first("sound/volume"), Some((Hub::Sound, "Sound")));
    assert!(labels("night & light").contains(&"Night light"));
    // Not everything on a page for its name, nor the middle of a word while a start fits.
    assert!(find("sound").len() < 10 && find("printer").is_empty());
    assert!(find("ai").iter().all(|f| f.label != "Mainboard"));
}

#[test]
fn systemd_is_not_a_system_drive() {
    assert_eq!(find("systemd").iter().map(crate::pages::Found::name).collect::<Vec<_>>(), ["Services"]);
    assert!(find("system drive").iter().any(|found| found.label == "System drive encryption"));
}

#[test]
fn everyday_words_lead_to_what_they_mean() {
    for (query, hub, key) in [
        ("wireless", Hub::Network, None),
        ("panel", Hub::Bar, None),
        ("video", Hub::Capture, None),
        ("airpods", Hub::Bluetooth, None),
        ("partitions", Hub::Disks, None),
        ("orientation", Hub::Displays, None),
        ("upgrade", Hub::Software, None),
        ("update", Hub::Software, None),
        ("uptime", Hub::System, Some("system.uptime")),
        ("bandwidth", Hub::Monitor, Some("chart network.received")),
        ("gestures", Hub::Workspaces, Some("workspaces.swipe")),
        ("earphones", Hub::Sound, Some("audio.output")),
        ("volume mixer", Hub::Sound, Some("list audio.programs")),
        ("app volume", Hub::Sound, Some("list audio.programs")),
        ("hibernate", Hub::Power, Some("power.hibernate")),
        ("sleep", Hub::Power, Some("power.suspend")),
        ("reboot to bios", Hub::Power, Some("power.firmware")),
        ("reboot", Hub::Power, Some("power.restart")),
        ("listening ports", Hub::Sentinel, Some("list network.listening")),
    ] {
        let found = find(query);
        let first = found.first().map(|first| (first.hub, first.key.as_deref()));
        assert!(first.is_some_and(|(at, row)| at == hub && (key.is_none() || row == key)), "{query}: {first:?}");
    }
}

#[test]
fn what_only_asks_for_the_password_is_not_about_it() {
    let labels = |query: &str| find(query).into_iter().map(|found| found.label).collect::<Vec<_>>();
    // SSH is set up to do without, which the next one tells of, and the last two are there to use instead.
    let about = [
        "Password",
        "Skip password prompts",
        "Docker without a password",
        "Start without a password",
        "Connect to another network",
        "Set up SSH",
        "SSH sign-in method",
        "Fingerprint",
        "Security key",
        "Accounts",
    ];
    assert_eq!(labels("password"), about);
    let terminal = labels("terminal");
    assert!(terminal.contains(&"Terminal") && !terminal.contains(&"Update firmware"), "{terminal:?}");
    // What else a hint says still counts.
    assert!(labels("website addresses").contains(&"DNS provider"));
}
