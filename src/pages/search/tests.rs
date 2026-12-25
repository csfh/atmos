use std::collections::BTreeSet;

use super::index::{PLACES, plain, words};
use super::matching::mistyped;
use super::options::{known_as, options};
use super::query::{joined, telling};
use super::reasons::{marks, told_by};
use super::settings::{find, fit, fitting, look_for};
use super::synonyms::ALSO;
use crate::hub::Hub;
use crate::metrics::Offered;
use crate::pages::{Entry, Found};

fn first(query: &str) -> Option<(Hub, &'static str)> {
    find(query).first().map(|f| (f.hub, f.label))
}

#[test]
fn every_other_name_is_of_a_place() {
    for (key, _) in ALSO {
        let known = PLACES.iter().any(|p| p.found.key.as_deref().unwrap_or(p.found.hub.slug()) == *key);
        assert!(known, "nothing is called {key}");
    }
}

#[test]
fn search_finds_settings_and_pages() {
    let has = |query, hub, label| find(query).iter().any(|f| (f.hub, f.label) == (hub, label));
    assert_eq!(first("blueto"), Some((Hub::Bluetooth, "Bluetooth")));
    assert!(has("night light", Hub::Displays, "Night light"));
    assert!(has("inner gaps", Hub::Windows, "Inner gaps"));
    assert!(has("SWAPP", Hub::Tweaks, "Swappiness"));
    assert!(find("zzz").is_empty());
    // By what a button in its row does.
    assert_eq!(first("remove the fingerprint"), Some((Hub::Security, "Fingerprint")));
    assert_eq!(first("stop recording"), Some((Hub::Capture, "Recording status")));
    assert_eq!(find("  ").len(), Hub::ALL.len());
    // Many of a thing are still that thing.
    for (query, label) in [("themes", "Theme"), ("theme", "Theme"), ("fonts", "Font"), ("borders", "Border")] {
        let setting = find(query).into_iter().find(|found| found.key.is_some());
        assert_eq!(setting.map(|found| found.label), Some(label), "{query}");
    }
}

/// "Lock, suspend, and shut down" is where to log out, and logging out is none of them.
#[test]
fn a_section_of_several_things_tells_little_of_each() {
    let labels = |query| find(query).iter().map(|found| found.label).collect::<Vec<_>>();
    assert!(!labels("suspend").contains(&"Log out"), "{:?}", labels("suspend"));
    assert!(!labels("layout").contains(&"Shadows"), "{:?}", labels("layout"));
    // Nothing is called so.
    assert!(labels("effects").contains(&"Shadows"), "{:?}", labels("effects"));
    // This section is about one thing.
    assert!(labels("keyboard").contains(&"Repeat rate"), "{:?}", labels("keyboard"));
}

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
        ("tearing", Hub::Displays, "Refresh rate"),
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
fn what_is_remembered_is_of_the_same_search() {
    for query in ["wifi", "wifi", "wifi settings", "zzz", "wifi", "blutooth", "blutooth", ""] {
        assert_eq!(find(query), look_for(query), "{query}");
        assert_eq!(fitting(query), fit(query), "{query}");
    }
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
        ("reset", Hub::Changes, "Changes"),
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
    assert_eq!(labels("paste"), ["Clipboard history"]);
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
    assert!(find("sound").len() < 8 && find("printer").is_empty());
    assert!(find("ai").iter().all(|f| f.label != "Mainboard"));
}

#[test]
fn nothing_is_found_twice() {
    let mut all: Vec<_> =
        PLACES.iter().filter(|p| p.found.key.is_some()).map(|p| (p.found.hub, p.found.label)).collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
    assert_eq!(find("wifi").iter().filter(|f| f.label == "Wi-Fi").count(), 1);
    assert_eq!(find("displays").iter().filter(|f| f.label == "Displays").count(), 1);
    // A switch by the name of its page is something else.
    assert_eq!(find("bluetooth").iter().filter(|f| f.label == "Bluetooth").count(), 2);
}

#[test]
fn what_was_typed_is_marked() {
    for (name, query, want) in [
        ("Night light", "LIGHT", vec![(6, 11)]),
        ("Night light", "li ni", vec![(0, 2), (6, 8)]),
        // The start of a word before the middle of one.
        ("Keypad pad", "pad", vec![(7, 10)]),
        ("Bluetooth", "tooth", vec![(4, 9)]),
        ("Bluetooth", "blue bluet", vec![(0, 5)]),
        ("Displays", "s", vec![]),
        ("Processor", "cpu", vec![]),
        ("Processor", " ", vec![]),
        ("Größe", "öß", vec![(2, 6)]),
        ("1.2-1 · 23 KB", "1.2-1", vec![(0, 5)]),
        ("Wi-Fi", "wi-fi", vec![(0, 5)]),
        ("Wi-Fi", "wifi", vec![(0, 5)]),
        ("Known Wi-Fi", "wif", vec![(6, 10)]),
        ("Audio Mute", "audiomute", vec![(0, 10)]),
        ("Größe 2", "größe2", vec![(0, 9)]),
        ("Bluetooth", "to", vec![]),
        // A part of a word that isn't there is no reason to be found.
        ("package-177", "1.2-1 age", vec![(4, 7)]),
    ] {
        assert_eq!(marks(name, query, 3), want, "{query} in {name}");
    }
}

#[test]
fn what_only_asks_is_not_marked() {
    for (query, want) in [
        ("how do i change my wallpaper", "change wallpaper"),
        ("Where is the clock?", "clock"),
        ("?", "?"),
        ("night light", "night light"),
        ("do", "do"),
        ("how do i", "how do i"),
        ("", ""),
    ] {
        assert_eq!(telling(query), want);
    }
    // Nor is a result explained by it.
    assert_eq!(told_by(Hub::Bar, "where is the clock?", |words| words.len() < 20).as_deref(), Some("Its clock"));
    let marked = |name: &str, query: &str| marks(name, &telling(query), 3);
    assert_eq!(marked("Restart the bar and dock", "how do i change my wallpaper"), []);
    assert_eq!(marked("Add a wallpaper", "how do i change my wallpaper"), [(6, 15)]);
}

#[test]
fn a_menu_lists_the_likeliest_first() {
    let zones = [
        "Africa/Lusaka",
        "America/Argentina/Tucuman",
        "America/Blanc-Sablon",
        "America/Managua",
        "America/New York",
        "Europe/Copenhagen",
        "Europe/London",
        "US/Eastern",
    ]
    .map(|name| Offered::new(name, name));
    for (query, want) in [
        ("us", vec!["US/Eastern"]),
        ("usa", vec!["Africa/Lusaka"]),
        ("lon", vec!["Europe/London"]),
        ("cuma", vec!["America/Argentina/Tucuman"]),
        ("agen", vec!["Europe/Copenhagen"]),
        ("man", vec!["America/Managua"]),
        ("york ame", vec!["America/New York"]),
        ("copenhagn", vec!["Europe/Copenhagen"]),
        ("lodnno", vec![]),
        ("kopenhagen", vec!["Europe/Copenhagen"]),
        ("lnodon", vec!["Europe/London"]),
        ("londno", vec!["Europe/London"]),
        ("mars", vec![]),
    ] {
        assert_eq!(options(&zones, query).iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), want, "{query}");
    }
    assert_eq!(options(&zones, " ").len(), zones.len());

    // Accents and the long minus need not be typed.
    let odd = ["Abidjan, Côte d’Ivoire", "Español", "UTC−5", "Türkçe"].map(|name| Offered::new(name, name));
    for (query, want) in
        [("cote d'ivoire", 0), ("espanol", 1), ("Español", 1), ("utc-5", 2), ("turkce", 3), ("TÜRKÇE", 3)]
    {
        assert_eq!(options(&odd, query), [&odd[want]], "{query}");
    }

    // What is called just that is before what only begins so.
    let fixed = ["UTC−1", "UTC", "UTC+1"].map(|name| Offered::new(name, name));
    assert_eq!(options(&fixed, "utc")[0].label, "UTC");

    // Other names find it too, below what is called so.
    let zones = [("Kolkata, India", "Asia/Calcutta"), ("Calcutta, Ohio", ""), ("New York", "US/Eastern")]
        .map(|(name, also)| Offered { also: also.into(), ..Offered::new(name, name) });
    for (query, want) in [
        ("calcutta", vec!["Calcutta, Ohio", "Kolkata, India"]),
        ("india asia", vec!["Kolkata, India"]),
        ("eastern", vec!["New York"]),
        ("easten", vec!["New York"]),
    ] {
        assert_eq!(options(&zones, query).iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), want, "{query}");
    }
}

#[test]
fn a_menu_tells_which_other_name_was_found() {
    let zone = |label: &str, also: &str| Offered { also: also.into(), ..Offered::new(label, label) };
    let west = zone("Los Angeles, United States", "America/Los Angeles, San Francisco, San Diego, USA, America");
    let danish = zone("Danish", "dk, Dansk, Denmark");
    for (option, query, want) in [
        (&west, "san fr", Some("San Francisco")),
        (&west, "san", Some("San Francisco")),
        (&west, "diego", Some("San Diego")),
        (&west, "san fransisco", Some("San Francisco")),
        (&west, "america", Some("America")),
        (&west, "diego united", Some("San Diego")),
        (&west, "los ang", None),
        (&west, "los angelse", None),
        (&west, "geles", None),
        (&west, "", None),
        (&danish, "dk", Some("dk")),
        (&danish, "dan", None),
        (&danish, "DANSK", Some("Dansk")),
    ] {
        assert_eq!(known_as(option, query), want, "{query}");
    }
}

#[test]
fn a_typo_is_one_slip() {
    for (asked, word) in [
        ("voluem", "volume"),
        ("blutooth", "bluetooth"),
        ("volumme", "volume"),
        ("vomume", "volume"),
        ("brigt", "brightness"),
    ] {
        assert!(mistyped(asked, word), "{asked}");
    }
    for (asked, word) in
        [("vlouem", "volume"), ("volt", "volume"), ("printer", "pointer"), ("volumes on", "volume"), ("window", "wide")]
    {
        assert!(!mistyped(asked, word), "{asked}");
    }
}

#[test]
fn an_address_is_not_found_by_words_that_it_does_not_have() {
    let words = words("com.mitchellh.ghostty");
    assert!(["com", "mitchellh", "ghostty", "mitchellhghostty"].iter().all(|word| words.iter().any(|w| w == word)));
    assert!(!words.iter().any(|word| word.starts_with("commit")), "{words:?}");
}

#[test]
fn systemd_is_not_a_system_drive() {
    assert_eq!(find("systemd").iter().map(|found| found.name()).collect::<Vec<_>>(), ["Services"]);
    assert!(find("system drive").iter().any(|found| found.label == "System drive encryption"));
}

#[test]
fn a_slip_in_a_name_is_understood_anywhere_in_it() {
    for (query, hub, label) in [
        ("pssword", Hub::Accounts, "Password"),
        ("buletooth", Hub::Bluetooth, "Bluetooth"),
        ("kayboard", Hub::Input, "Keyboard layout"),
        ("vlume", Hub::Sound, "Volume"),
        ("tehme", Hub::Appearance, "Theme"),
        ("powr", Hub::Power, "Power"),
        ("sond", Hub::Sound, "Sound"),
        ("wfi", Hub::Network, "Wi-Fi"),
    ] {
        let found = find(query);
        assert!(found.iter().take(4).any(|f| (f.hub, f.label) == (hub, label)), "{query}: {found:?}");
    }
    // What isn't here isn't taken for something else.
    for query in ["printer", "hotspot", "gps", "lid", "ping", "mail"] {
        assert!(find(query).is_empty(), "{query}: {:?}", find(query));
    }
}

#[test]
fn a_list_finds_what_is_nearly_called_that() {
    let rows = [("Spotify", "Music"), ("Firefox", "Browses the web"), ("Files", "Shows folders")];
    let rows = rows.map(|(title, detail)| Entry { title: title.into(), detail: detail.into(), ..Entry::default() });
    let found = |query| crate::pages::sought(&rows, query).iter().map(|row| row.title.as_str()).collect::<Vec<_>>();
    assert_eq!(found("psotify"), ["Spotify"]);
    assert_eq!(found("frefox"), ["Firefox"]);
    assert_eq!(found("web"), ["Firefox"]);
    // Of what is told of a row, such a slip is no part.
    assert!(found("msuic").is_empty() && found("flies on").is_empty());
}

/// Words that people use for what has another name here.
#[test]
fn a_word_too_many_is_no_dead_end() {
    for (query, hub, label) in [
        ("change wallpaper", Hub::Appearance, "Wallpaper"),
        ("own photo", Hub::Appearance, "Add a wallpaper"),
        ("make text bigger", Hub::Appearance, "Text size"),
        ("set my username", Hub::Accounts, "Username"),
        ("wifi password", Hub::Network, "Connect to another network"),
        ("battery percentage", Hub::Power, "Battery level"),
        ("volume knob", Hub::Sound, "Volume"),
        ("shutdown", Hub::Power, "Shut down"),
        ("sign out", Hub::Power, "Log out"),
        ("reboot", Hub::Power, "Restart"),
        ("hide the bar", Hub::Bar, "Show the bar"),
        ("lock after 5 minutes", Hub::Idle, "Lock the screen after"),
        ("start an app on boot", Hub::Applications, "Startup apps"),
    ] {
        assert!(find(query).iter().take(3).any(|f| (f.hub, f.label) == (hub, label)), "{query}: {:?}", first(query));
    }
    // All of the words still say more than some of them.
    assert!(find("night light").iter().all(|f| f.hub == Hub::Displays));
    // Nothing is made of nothing.
    for query in ["zzz", "zzz qqq", "how to zzz"] {
        assert_eq!(first(query), None, "{query}");
    }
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

/// What is called just what is asked for comes before a page that only tells of it, or that it is on. A page
/// that is called so too stays first, as does one that is meant by the word where the setting is on another.
#[test]
fn a_setting_of_that_name_comes_before_the_page() {
    let table = [
        ("wallpaper", Hub::Appearance, "Wallpaper"),
        ("wallp", Hub::Appearance, "Wallpaper"),
        ("vpn", Hub::Network, "VPN"),
        ("volume", Hub::Sound, "Volume"),
        ("bluetooth", Hub::Bluetooth, "Bluetooth"),
        // The bar has one, but this is mostly the wallpaper.
        ("background", Hub::Appearance, "Appearance"),
        // None is called just that.
        ("mouse", Hub::Input, "Input"),
        ("uninstall", Hub::Applications, "Applications"),
    ];
    for (query, hub, label) in table {
        assert_eq!(first(query), Some((hub, label)), "{query}");
    }
    // The page is still there.
    assert!(find("wallpaper").contains(&Found::page(Hub::Appearance)));
}
