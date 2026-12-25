//! What the search in the sidebar finds.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::LazyLock;
use std::thread::LocalKey;

use super::chords::{Chord, only_keys};
use super::{
    Entry, Found, Item, Look, Mark, SEARCHED, Thing, hint_of, home_of, list_of, of, searched_with, sought_in,
    theme_place,
};
use crate::hub::Hub;
use crate::metrics::{AppearanceThemesRow, Metric, Offered, Reading};
use crate::state::AppState;
use crate::theme::Palette;

/// How many settings search lists, after the pages.
pub const MOST: usize = 24;

/// The tables whose rows are found by name, on whatever page they are. Those of equal fit are listed in
/// this order.
pub const THINGS: [Metric; 14] = [
    Metric::AppsInstalled,
    Metric::AgentsInstalled,
    Metric::AppearanceThemes,
    Metric::BluetoothDevices,
    Metric::NetworkWifiNetworks,
    Metric::NetworkVpns,
    Metric::InputDevices,
    Metric::DisksMounted,
    Metric::DisksDrives,
    Metric::ProfilesSaved,
    Metric::AudioPrograms,
    Metric::ServicesUser,
    Metric::ServicesSystem,
    Metric::KeysShortcuts,
];

/// How many of them search lists.
const MOST_THINGS: usize = 8;

/// And how many shortcuts after those. Many are nearly the same, such as one for each workspace.
const MOST_SHORTCUTS: usize = 4;

/// And how many services, last of all. There are hundreds, and few are ever looked for.
const MOST_SERVICES: usize = 4;

/// What people also call a page, by its name on the command line, or a row, by its key. The first is what it is
/// mostly called: of several that are found alike by one word, those that begin with it come first.
const ALSO: &[(&str, &str)] = &[
    ("workspaces", "virtual desktops multitasking"),
    // Pages
    ("appearance", "style look themes background"),
    ("applications", "apps autostart startup programs uninstall"),
    ("changes", "undo revert reset history log go back"),
    ("defaults", "default app open with"),
    ("diagnostics", "problems errors troubleshoot logs help support bug journal fix repair"),
    ("disks", "storage ssd nvme hard drive free full mounted partitions"),
    (
        "displays",
        "arrange arrangement position screen external monitor refresh rate hz scaling hidpi rotate orientation fractional second dual multiple projector tv hdmi",
    ),
    ("environment", "env path"),
    ("agentic", "ai mcp claude codex"),
    ("input", "trackpad"),
    ("keybindings", "shortcuts hotkeys keys bindings rebind remap"),
    ("favorites", "pin bookmark star page pages"),
    ("network", "internet ethernet wireless lan wired cable"),
    ("bluetooth", "earbuds airpods headphones headset gamepad controller joystick connect pair"),
    ("capture", "video screencast print screen printscreen prtsc take"),
    ("bar", "panel taskbar waybar status plugins"),
    ("bar.visible", "hide missing gone hidden disappeared"),
    ("bar.weather_location", "city place town forecast temperature region where"),
    ("bar.weather_units", "temperature celsius fahrenheit metric imperial wind forecast"),
    ("bar.week_start", "calendar monday sunday saturday starts"),
    ("bar.clock", "time date seconds 12-hour 24-hour 12h 24h am pm week"),
    ("list bar.widgets", "tray indicators modules remove delete order reorder plugins"),
    ("bar.restart", "shell frozen missing gone broken not working fix reset"),
    ("bar.position", "move top bottom left right side"),
    ("power", "energy"),
    // "Hot" is no hotkey.
    ("monitor", "hot"),
    ("hardware", "about this machine device manager computer specs specifications model"),
    ("omafile", "dotfiles"),
    ("services", "systemd daemons units"),
    ("software", "package uninstall pacman aur flatpak programs updates upgrade app store"),
    ("sound", "audio headphones headset"),
    ("tweaks", "sysctl performance"),
    ("windows", "hyprland"),
    ("notifications", "alerts toasts popups"),
    ("system", "info information os time"),
    // Monitor and hardware
    ("chart cpu.usage", "cpu high"),
    ("chart system.load", "average cpu slow busy"),
    ("chart network.sent", "bandwidth upload"),
    ("chart network.received", "bandwidth download"),
    ("chart memory.usage", "ram free full"),
    ("chart gpu.usage", "gpu"),
    ("chart gpu.power", "gpu watts"),
    ("chart sensors.temperature", "heat hot overheating cpu processor gpu"),
    ("chart sensors.fans", "speed rpm cooling loud"),
    ("list sensors.temperature", "heat hot overheating cpu processor gpu"),
    ("list sensors.fans", "rpm cooling noise noisy loud"),
    ("list gpu.memory_used", "vram gpu video"),
    (
        "list system.processes",
        "processes task manager kill force quit slow lag frozen hangs running using memory process end stop app responding respond wontclose appwontclose",
    ),
    ("list network.listening", "open ports in use using programs listening docker container"),
    ("list diagnostics.problems", "problems errors crash failed broken wrong health"),
    ("hardware.processor", "cpu"),
    ("memory.total", "ram"),
    ("hardware.mainboard", "motherboard"),
    ("hardware.bios", "uefi bios"),
    ("list hardware.graphics", "gpu card nvidia amd intel"),
    ("list accounts.groups", "membership member permissions rights access"),
    // Look
    ("wallpapers", "background picture image remove delete"),
    ("appearance.add_icon_set", "install download git icons"),
    ("appearance.browse_themes", "website find more"),
    ("appearance.add_theme", "install download git themes"),
    ("appearance.add_wallpaper", "own background picture photo image video"),
    ("list dock.pinned", "pin unpin add move order reorder sort arrange"),
    ("dock.visibility", "launcher taskbar hide autohide missing gone hidden disappeared"),
    ("appearance.wallpaper_intros", "background animation animated moving wallpaper startup"),
    ("appearance.dark", "light mode theme"),
    ("appearance.text_size", "font size bigger larger tiny small everything"),
    ("appearance.font", "typeface fonts text family monospace"),
    ("system.boot_colors", "plymouth splash"),
    ("displays.night_light", "blue light mode eye strain redshift warm sunset sunrise yellow orange tint screen"),
    ("displays.night_light_schedule", "automatic automatically timer sunset sunrise"),
    ("displays.brightness", "screen monitor backlight dim darker brighter"),
    ("list displays.connected Resolution", "screen monitor 4k"),
    (
        "list displays.connected Refresh rate",
        "screen monitor hz hertz frequency 60hz 120hz 144hz 165hz 240hz flicker flickering stutter stuttering fps tearing choppy",
    ),
    (
        "list displays.connected Scale",
        "screen monitor scaling hidpi dpi fractional zoom tiny small bigger everything blurry",
    ),
    ("list displays.connected Rotation", "screen monitor rotate orientation portrait landscape turn upside down"),
    ("icon-sets", "icon theme"),
    ("bar.background", "transparent transparency opacity"),
    ("windows.corners", "rounded radius"),
    ("windows.layout", "layout floating split snap"),
    ("windows.single_square", "one 1-window aspect ratio ultrawide wide centered"),
    ("windows.no_gaps", "gapless without no hide off"),
    ("windows.gaps_in", "spacing padding"),
    ("windows.gaps_out", "spacing margin padding"),
    ("windows.border", "width thickness"),
    ("windows.transparency", "transparent opacity opaque glass see-through solid"),
    ("windows.inactive_opacity", "transparency transparent"),
    ("notifications.do_not_disturb", "dnd silence mute focus no not showing missing popups"),
    ("notifications.show_recent", "history missed old past earlier"),
    ("appearance.accent", "color colour highlight gtk"),
    ("themes", "palette colour light dark themes color scheme remove delete"),
    // Input
    ("input.sensitivity", "mouse pointer cursor fast slow sensitivity sensitive faster slower"),
    ("input.left_handed", "right click"),
    ("input.scroll_factor", "speed mouse wheel fast slow"),
    ("input.touchpad_scroll_factor", "speed two finger trackpad"),
    ("input.repeat_rate", "typing speed"),
    ("input.natural_scroll", "direction reverse invert wrong way backwards inverted"),
    ("input.touchpad_natural_scroll", "direction reverse invert two finger trackpad wrong way backwards inverted"),
    ("input.tap_to_click", "trackpad"),
    ("input.disable_while_typing", "trackpad"),
    ("list workspaces.layouts", "dwindle tiling scrolling floating"),
    ("workspaces.swipe", "gestures trackpad"),
    ("list workspaces.rules", "display monitor screen assign keep open persistent"),
    ("input.layout", "language qwerty second another switch wrong"),
    (
        "input.caps_lock",
        "compose escape ctrl control accents accented letters special characters umlauts symbols euro sign",
    ),
    ("accessibility.reduce_motion", "animations"),
    ("accessibility.cursor_size", "mouse pointer bigger larger"),
    ("accessibility.zoom", "magnifier"),
    (
        "input.add_compose",
        "key emoji smiley snippet signature type phrase xcompose accents umlauts special characters symbols unicode",
    ),
    (
        "list input.compose",
        "key emoji smiley accents accented letters umlauts special characters symbols unicode euro sign change remove delete",
    ),
    ("list input.devices", "usb input mouse keyboard"),
    // Device
    (
        "list bluetooth.devices",
        "battery mouse keyboard headphones headset earbuds controller forget unpair disconnect remove delete",
    ),
    (
        "disks.show_usage",
        "what takes up space free up clean cleanup up largest biggest big files folders treemap disktree",
    ),
    ("list disks.mounted", "usb stick usage used full free storage clean cleanup up encrypted encryption luks"),
    ("list disks.drives", "usb stick eject unmount remove health smart ssd hard drive failing"),
    ("network.sent", "data usage traffic"),
    ("network.received", "data usage traffic"),
    ("network.wifi_join", "password hidden ssid join"),
    ("audio.output", "speakers output headphones headset earphones earbuds hdmi"),
    ("audio.input", "input microphone headset"),
    ("audio.volume", "loud louder quiet quieter"),
    ("list audio.programs", "mixer app apps single each"),
    ("audio.muted", "silence muted"),
    ("audio.microphone_muted", "mic muted nobody can hear me others"),
    ("atmos.reset", "reset undo all restore original factory defaults"),
    ("audio.restart", "no sound broken not working fix pipewire reset crackling"),
    ("audio.microphone_use", "mic listening spying privacy"),
    ("audio.test_microphone", "mic check try speak voice"),
    ("audio.test", "try speakers headphones check hear no stereo left right"),
    ("capture.text", "ocr recognize text recognition"),
    ("capture.qr", "barcode qrcode"),
    ("capture.color", "picker color eyedropper hex hyprpicker"),
    ("capture.screenshot_folder", "folder directory save location"),
    ("capture.recording_folder", "folder directory save location"),
    ("capture.screenshot_format", "jpg jpeg webp"),
    ("list diagnostics.crashes", "crash crashed crashes core dump coredump segfault mute silence"),
    ("list diagnostics.hardware", "test drivers broken defective faulty"),
    ("capture.show_clipboard", "copied copy paste manager clear delete"),
    ("capture.recording_webcam", "camera face video"),
    ("capture.webcam_use", "camera light watching spying privacy"),
    ("capture.recording_sound", "audio microphone mic voice silent mute without no missing"),
    ("capture.recording_format", "mkv webm gif"),
    ("network.connection", "ethernet lan cable wired link speed"),
    ("network.address", "ip"),
    ("list network.interfaces", "mac address adapter card"),
    ("network.gateway", "gateway"),
    ("network.dns", "servers resolver nameserver"),
    ("list notifications.reminders", "cancel remove delete"),
    ("notifications.add_reminder", "timer alarm countdown remind"),
    ("list keys.shortcuts", "change edit remove delete"),
    ("keys.add_shortcut", "hotkey keybinding bind rebind remap key custom macro"),
    ("list profiles.saved", "remove delete update switch"),
    ("bar.add_plugin", "widget extension install"),
    ("list network.vpns", "tailscale wireguard openvpn connect disconnect"),
    ("network.speed_test", "bandwidth slow internet wifi"),
    ("disks.trash", "recycle bin deleted files clean cleanup free up space"),
    ("disks.speed_test", "benchmark slow ssd nvme disk throughput"),
    ("network.wifi", "wireless wlan airplane flight mode ssid wfi wify forget network show qr code share guest"),
    ("power.profile", "performance battery mode saver saving eco economy gaming games drain drains life longer"),
    ("battery.charge", "percentage level"),
    ("battery.charge_limit", "battery health threshold charge 80 percent"),
    ("power.suspend", "sleep"),
    ("power.hibernate", "sleep to disk"),
    ("power.hibernation_space", "swap swapfile"),
    ("power.firmware", "bios uefi reboot setup boot order"),
    ("power.log_out", "logout logoff sign exit"),
    ("power.restart", "reboot"),
    ("power.shut_down", "poweroff off turn halt"),
    ("system.restart_needed", "reboot"),
    ("idle.suspend", "sleep never wont doesnt"),
    ("idle.screensaver_enabled", "screen saver"),
    ("idle.show_screensaver", "screen saver preview test try"),
    ("idle.screensaver_text", "screen saver branding logo ascii art"),
    ("idle.draw_screensaver", "screen saver screensaver branding logo ascii art image photo"),
    ("idle.lock", "screen timeout off turn turns blank auto automatic automatically wont doesnt"),
    (
        "idle.stay_awake",
        "caffeine sleep never dont prevent keep screen on turning presentation mode wont doesnt lock locks",
    ),
    // Apps
    ("defaults.browser", "default web links urls websites"),
    ("defaults.terminal", "default console shell"),
    ("defaults.editor", "default text"),
    ("defaults.agent", "default"),
    ("list hooks.scripts", "remove delete edit disable"),
    ("hooks.add", "automation automate command event"),
    (
        "list apps.startup",
        "autostart startup boot apps programs login items start run login automatically opens by itself disable stop prevent",
    ),
    ("list apps.installed", "uninstall remove delete programs launch dock pin"),
    ("apps.add_terminal", "tui launcher shortcut"),
    ("apps.add_web", "install website site shortcut pwa launcher url"),
    ("list software.packages", "uninstall remove apps programs delete"),
    // Admin
    ("system.hostname", "computer device name rename change"),
    ("system.language", "locale translation translate country"),
    (
        "system.formats",
        "locale region format 24 hour clock metric imperial miles kilometers decimal comma separator a4 letter first day week starts",
    ),
    ("system.timezone", "time location change daylight saving summer clock wrong"),
    ("system.clock", "ntp time sync synchronize wrong"),
    ("system.network_time", "ntp time sync clock wrong"),
    ("system.snapshot", "backup take"),
    ("system.restore_snapshot", "recovery backup recover rollback roll undo update downgrade"),
    ("system.kernel", "linux version"),
    ("system.update", "upgrade install updates"),
    ("system.uptime", "uptime"),
    ("list system.channels", "changelog stable release beta edge rc dev"),
    ("system.update_reminder", "update notifications reminder"),
    ("system.omarchy", "version os operating system"),
    ("drivers.mesa", "opengl vulkan"),
    ("omafile.save", "export backup transfer move sync new machine computer copy laptop pc"),
    ("omafile.use", "restore import"),
    ("accounts.password", "change new login drive disk encryption luks"),
    ("accounts.full_name", "change my real"),
    ("accounts.picture", "avatar photo profile user"),
    ("accounts.git_name", "author commit github gitlab"),
    ("accounts.git_email", "author commit github gitlab"),
    ("accounts.user", "username login"),
    ("security.secure_boot", "uefi bios secureboot"),
    ("security.drive_encryption", "encrypted disk luks bitlocker"),
    ("security.passwordless_start", "passwordless login auto autologin boot unlock luks"),
    ("security.ssh_server", "sshd openssh remote login access remotely"),
    ("security.ssh_agent", "passphrase keyring git remember"),
    ("security.ssh_command", "sign in remotely remote login"),
    ("security.ssh_sign_in", "authorized keys authentication login"),
    ("security.passwordless_docker", "passwordless sudoless sudo root group container"),
    ("security.passwordless_sudo", "passwordless often asks sudo root admin administrator"),
    ("security.fingerprint", "touch id"),
    ("security.key", "yubikey fido passkey 2fa two factor authentication"),
    ("tweaks.file_watches", "inotify watches watchers"),
    ("tweaks.crash_reports", "crash crashed report reports core dump coredump"),
    ("list environment.variables", "proxy secrets api key token change edit remove delete unset"),
];

/// The settings that each item of a list has, in a row of their own. Search leads to those of the first.
const WITHIN: &[(Metric, &[&str])] =
    &[(Metric::DisplaysConnected, &["Resolution", "Refresh rate", "Scale", "Rotation"])];

/// A page or a row, and what it can be found by.
struct Place {
    found: Found,
    label: Vec<String>,
    also: Vec<String>,
    /// What stands around it: its hint, its section and its buttons.
    about: Vec<String>,
    /// The same without a section that is called by several things, such as "Lock, suspend, and shut down". Each
    /// of its settings is only one of them.
    closely: Vec<String>,
    /// The name of its page, which narrows a search but finds nothing alone.
    page: Vec<String>,
}

/// The words of a text as they are compared, and each two in a row as one: "Wi-Fi" is "wifi" too. Not what an
/// address begins with, or `com.mitchellh.ghostty` would be found by "commit", nor a "system drive" by "systemd",
/// the "time remaining" by "timer" and what is "past earlier" ones by "paste".
fn words(text: &str) -> Vec<String> {
    let mut words = plain(text);
    let chance = |pair: &[String]| match pair[0].as_str() {
        "com" | "org" => true,
        "system" => pair[1].starts_with('d'),
        "time" => pair[1].starts_with('r'),
        "past" => pair[1].starts_with('e'),
        _ => false,
    };
    let pairs = words.windows(2).filter(|pair| !chance(pair));
    let pairs: Vec<_> = pairs.map(<[String]>::concat).collect();
    words.extend(pairs);
    words
}

fn plain(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// A hint without what it tells of being used, which is the same for many: who looks for the password
/// doesn't look for all that ask for it, nor who looks for default apps for what the kernel's defaults are.
fn what_it_is(hint: &str) -> String {
    let used =
        ["Asks for", "Asks you", "Opens in a terminal", "You will need", "Linux\u{a0}default", "Arch\u{a0}Linux"];
    let told = hint.split_inclusive(". ").filter(|sentence| !used.iter().any(|begins| sentence.starts_with(begins)));
    told.collect()
}

/// The description of a page without what would find it for something else. What is shown "over time" has nothing
/// to do with the time, and some of what is listed is a setting by itself, which comes before its page.
fn searched(hub: Hub) -> String {
    let about = hub.description();
    match hub {
        Hub::Appearance => about.replace("app icons, ", ""),
        Hub::Defaults => about.replace("browser, terminal, editor, and coding agent", "apps"),
        _ => about.replace("over time", ""),
    }
}

static PLACES: LazyLock<Vec<Place>> = LazyLock::new(|| {
    let mut told = BTreeSet::new();
    let also = |key: &str| ALSO.iter().find(|(of, _)| *of == key).map_or(Vec::new(), |(_, also)| words(also));
    let mut places = Vec::new();
    for &hub in Hub::ALL {
        places.push(Place {
            found: Found { hub, key: None, label: hub.label(), section: "", thing: None },
            label: words(hub.label()),
            also: also(hub.slug()),
            about: [words(hub.group().label()), words(&searched(hub))].concat(),
            closely: Vec::new(),
            page: Vec::new(),
        });
        for section in of(hub) {
            let titled = words(section.title);
            let closely = if section.title.contains(" and ") { Vec::new() } else { titled.clone() };
            for item in section.items {
                let (label, hint) = match item {
                    Item::Set(_, label, hint) | Item::With(_, label, hint, _) => (*label, *hint),
                    Item::Run(run) => (run.label, run.hint),
                    Item::List(_) if !section.title.is_empty() => (section.title, ""),
                    Item::Chart(_, label) => (*label, "chart history"),
                    Item::Draw(drawing, _) => match drawing.chooses() {
                        Some((_, label, _)) => (label, ""),
                        None => continue,
                    },
                    _ => continue,
                };
                // A list under a setting of the same name is in the same place.
                if !told.insert((hub, label)) {
                    continue;
                }
                let mut own = words(&what_it_is(hint));
                // What its buttons do is found too.
                own.extend(item.runs().iter().flat_map(|run| words(run.label)));
                let key = match item {
                    // What is drawn has rows of its own.
                    Item::Draw(drawing, _) => drawing.chooses().map(|(.., place)| place.into()).unwrap_or_default(),
                    _ => item.key(),
                };
                places.push(Place {
                    label: words(label),
                    also: also(&key),
                    about: [&titled[..], &own].concat(),
                    closely: [&closely[..], &own].concat(),
                    page: words(hub.label()),
                    found: Found { hub, key: Some(key.clone()), label, section: section.title, thing: None },
                });
                let rows = WITHIN
                    .iter()
                    .filter(|(table, _)| matches!(item, Item::List(_)) && item.metrics().first() == Some(table));
                for &label in rows.flat_map(|(_, rows)| *rows) {
                    let key = format!("{key} {label}");
                    places.push(Place {
                        label: words(label),
                        also: also(&key),
                        about: titled.clone(),
                        closely: closely.clone(),
                        page: words(hub.label()),
                        found: Found { hub, key: Some(key), label, section: section.title, thing: None },
                    });
                }
            }
        }
    }
    places
});

/// Whether a word of the query means a word of a place.
type Means = fn(&str, &str) -> bool;

/// Whether a word has another in it. Of four letters or less that is chance: there is a "lid" in "solid", and a
/// "ping" in "typing".
fn within(asked: &str, word: &str) -> bool {
    asked.chars().count() > 4 && word.contains(asked)
}

/// What was last found, and for what. Pages and settings are always the same, and the window asks for each
/// frame.
type Last = RefCell<Option<(String, Vec<Found>)>>;

/// What was found for this query the last time, or else what is found now.
fn once(last: &'static LocalKey<Last>, query: &str, find: fn(&str) -> Vec<Found>) -> Vec<Found> {
    let known = last.with_borrow(|last| last.as_ref().filter(|(of, _)| of == query).map(|(_, found)| found.clone()));
    known.unwrap_or_else(|| {
        let found = find(query);
        last.set(Some((query.into(), found.clone())));
        found
    })
}

/// Finds pages and settings that have every word of the query, or else the ones that have them but for a
/// typo, or have the most of it. Pages come first, and names before descriptions.
pub fn find(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, look_for)
}

/// The same without what only has the most of it, or has it but for a typo.
pub fn finding(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, |query| meant(subject(query)))
}

fn look_for(query: &str) -> Vec<Found> {
    // "Move the bar" is not about the apps in "the" dock. As the last word it may become "theme".
    let words: Vec<&str> = query.split_whitespace().collect();
    let last = words.len().saturating_sub(1);
    let said = words.iter().enumerate().filter(|(i, word)| *i == last || !word.eq_ignore_ascii_case("the"));
    let query = &*said.map(|(_, word)| *word).collect::<Vec<_>>().join(" ");
    let all = whole(query);
    let mut found = look_for_subject(subject(query));
    // "Restore settings" is about what has both words, though most of what is found is a setting.
    let called = |found: &Found| {
        let place = PLACES.iter().find(|place| place.found == *found);
        place.is_some_and(|p| all.iter().all(|asked| p.label.iter().chain(&p.also).any(|word| word == asked)))
    };
    if subject(query) != query {
        found.sort_by_key(|found| !called(found));
    }
    found
}

fn look_for_subject(query: &str) -> Vec<Found> {
    let guess = |found: Vec<Found>, by: fn(&str) -> Vec<Found>| if found.is_empty() { by(query) } else { found };
    let found = guess(meant(query), |query| by(query, &[mistyped]));
    let found = guess(found, misspelled);
    guess(found, |query| closest(&joined(&whole(query))))
}

/// What fits a query. Where that only tells of it, what is called so without the words that say that somebody
/// wants to do something: "change password" is the password, and not what else makes changes without one.
fn meant(query: &str) -> Vec<Found> {
    let found = fitting(query);
    if any_called(&found, query) {
        return found;
    }
    let without = |aside: fn(&str) -> bool| {
        let about: Vec<&str> = query.split_whitespace().filter(|word| !aside(&word.to_lowercase())).collect();
        about.join(" ")
    };
    // "Why does my screen turn off" is about a screen that turns off, not about any screen.
    let asked = without(|word| ASKING.contains(&word));
    if asked != query && !plain(&asked).is_empty() {
        let named = fitting(&asked);
        if any_called(&named, &asked) {
            return named;
        }
    }
    let about = without(is_aside);
    if about == query || plain(&about).is_empty() {
        return found;
    }
    let mut named = fit(&about);
    if !any_called(&named, &about) {
        // It begins "settings", which most of these are.
        let set = query.split_whitespace().next().is_some_and(|word| word.eq_ignore_ascii_case("set"));
        return if set && !named.is_empty() { named } else { found };
    }
    // The setting is what to do something with, and not a page that only tells of it, nor any page where a
    // setting is called just that.
    let said = plain(&about);
    let exact = |found: &Found| found.key.is_some() && plain(found.label).iter().all(|word| said.contains(word));
    let exact = named.iter().any(exact);
    named.retain(|found| found.key.is_some() || !exact && any_called(std::slice::from_ref(found), &about));
    named
}

/// A query without what everything here is: "theme settings" are those of the theme.
fn subject(query: &str) -> &str {
    const KINDS: [&str; 5] = ["settings", "setting", "options", "preferences", "configuration"];
    match query.trim_end().rsplit_once(' ') {
        Some((rest, last)) if !rest.trim().is_empty() && KINDS.contains(&last.to_lowercase().as_str()) => rest,
        _ => query,
    }
}

/// "Wi-fi" is one word, or it would find whatever has a "wi" and a "fi". "Sound/volume" is two.
fn whole(query: &str) -> Vec<String> {
    query.split_whitespace().map(|word| plain(word).concat()).filter(|word| !word.is_empty()).collect()
}

/// Finds pages and settings that have every word of the query.
pub fn fitting(query: &str) -> Vec<Found> {
    thread_local!(static LAST: Last = const { RefCell::new(None) });
    once(&LAST, query, fit)
}

fn fit(query: &str) -> Vec<Found> {
    if plain(query).is_empty() {
        return Hub::ALL.iter().map(|&hub| Found::page(hub)).collect();
    }
    // The middle of a word is only looked at when no word begins like that.
    by(query, &[|asked, word| word.starts_with(asked), within])
}

/// Whether one of these pages and settings is called what is asked for, or also called that. The others only
/// tell of it.
pub fn any_called(found: &[Found], query: &str) -> bool {
    let query = subject(query);
    let (parts, whole) = (plain(query), whole(query));
    let ways = [&joined(&whole), &whole, &parts];
    let begins = |words: &[String], asked: &String| words.iter().any(|word| word.starts_with(asked.as_str()));
    let called = |place: &Place| {
        let own = |asked: &String| begins(&place.label, asked) || begins(&place.also, asked);
        let fits = |words: &[String]| words.iter().any(own) && words.iter().all(|w| own(w) || begins(&place.page, w));
        ways.iter().any(|words| fits(words))
    };
    PLACES.iter().filter(|place| found.contains(&place.found)).any(called)
}

/// Finds what has every word of the query, in the first of these ways that finds anything.
fn by(query: &str, ways: &[Means]) -> Vec<Found> {
    let (parts, whole) = (plain(query), whole(query));
    let joined = joined(&whole);
    // Mostly they are the same.
    let mut queries = vec![&joined, &whole, &parts];
    queries.dedup();
    let tries = ways.iter().flat_map(|means| queries.iter().map(|query| (*query, *means)));
    tries.map(|(query, means)| search(query, means)).find(|found| !found.is_empty()).unwrap_or_default()
}

/// All that a table has names for. `home` is where the page has it.
fn named(s: &AppState, table: Metric, home: &Found) -> Vec<Thing> {
    if table == Metric::AppearanceThemes {
        let theme = |theme: AppearanceThemesRow| Thing {
            place: theme_place(&theme.slug),
            look: Look::Theme(Palette::of(&theme)),
            name: theme.name,
        };
        return s.metrics.table().into_iter().map(theme).collect();
    }
    let Some(list) = &home.key else { return Vec::new() };
    let thing = |entry: Entry| {
        let look = match entry.mark {
            Some(Mark::App(file)) if !file.is_empty() => Look::App(file),
            None if home.hub == Hub::Keybindings => Look::Keys(entry.keys.join(" or ")),
            _ => Look::Page,
        };
        Thing { place: format!("{list} {}", entry.key), name: entry.title, look }
    };
    list_of(home.hub, list).map_or(Vec::new(), |of| (of.rows)(s).into_iter().map(thing).collect())
}

/// What has a name of its own on this machine, and the words of that.
struct Named {
    found: Found,
    own: Vec<String>,
    /// With each two in a row as one.
    all: Vec<String>,
}

/// All of them, and the readings they are made from. There are hundreds, and a search asks for them in every
/// frame.
pub struct Names {
    of: Vec<Option<Rc<Reading>>>,
    all: Vec<Named>,
}

/// The tables with the names, and what else is needed for their rows.
static TOLD_BY: LazyLock<Vec<Metric>> = LazyLock::new(|| {
    let mut all = THINGS.to_vec();
    for home in THINGS.into_iter().filter_map(home_of) {
        let list = home.key.as_ref().and_then(|key| list_of(home.hub, key));
        all.extend(list.map_or(&[][..], |list| list.metrics).iter().filter(|metric| !THINGS.contains(metric)));
    }
    all
});

/// The names, made again when one of the readings is another.
fn names(s: &AppState) -> Rc<Names> {
    let same = |names: &&Rc<Names>| {
        names.of.iter().zip(&*TOLD_BY).all(|(had, &metric)| match (had, s.metrics.held(metric)) {
            (Some(had), Some(now)) => Rc::ptr_eq(had, now),
            (had, now) => had.is_none() && now.is_none(),
        })
    };
    if let Some(names) = s.names.borrow().as_ref().filter(same) {
        return names.clone();
    }
    let mut all = Vec::new();
    let homes = THINGS.into_iter().filter_map(|table| Some((table, home_of(table)?)));
    for (table, home) in homes.chain([(Metric::KeysShortcuts, Found::own_shortcuts())]) {
        all.extend(named(s, table, &home).into_iter().map(|thing| Named {
            own: plain(&thing.name),
            all: words(&thing.name),
            found: Found { thing: Some(thing), ..home.clone() },
        }));
    }
    let of = TOLD_BY.iter().map(|&metric| s.metrics.held(metric).cloned()).collect();
    let names = Rc::new(Names { of, all });
    *s.names.borrow_mut() = Some(names.clone());
    names
}

/// Finds what has a name of its own on this machine, such as a device or an app: every word of the
/// query begins a word of the name, or is within one. A single letter finds none.
pub fn things(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    // A shortcut is found by its keys, too.
    if let Some(chord) = Chord::of(query) {
        let keys = |name: &Named| match &name.found.thing.as_ref()?.look {
            Look::Keys(all) => all.split(" or ").filter_map(|keys| chord.rank(keys)).min().filter(|rank| *rank < 2),
            _ => None,
        };
        let found = ranked(s, query, keys);
        if !found.is_empty() || only_keys(query).is_some() {
            return found;
        }
    }
    ranked(s, query, |name| {
        let all = |means: Means| asked.iter().all(|asked| name.all.iter().any(|word| means(asked, word)));
        let first = || name.all.first().is_some_and(|word| word.starts_with(&asked[0]));
        match () {
            () if all(|asked, word| word.starts_with(asked)) => Some(usize::from(!first())),
            () if all(within) => Some(2),
            () => None,
        }
    })
}

/// What people want to do with something that has a name: "uninstall firefox", "switch to tokyo night".
const DOING: &[&str] = &[
    "a",
    "an",
    "app",
    "apply",
    "change",
    "close",
    "connect",
    "delete",
    "disconnect",
    "edit",
    "eject",
    "end",
    "for",
    "forget",
    "from",
    "kill",
    "launch",
    "my",
    "of",
    "open",
    "pair",
    "quit",
    "remove",
    "restart",
    "run",
    "s",
    "set",
    "start",
    "stop",
    "switch",
    "the",
    "to",
    "uninstall",
    "unpair",
    "use",
];

/// What the things of a page are called, besides what the page is.
fn kind_of(hub: Hub) -> &'static str {
    match hub {
        Hub::Applications => "app program",
        Hub::Agentic => "agent",
        Hub::Appearance => "theme",
        Hub::Bluetooth | Hub::Input => "device",
        Hub::Network => "wi-fi vpn",
        Hub::Disks => "drive",
        Hub::Sound => "volume audio mute unmute",
        Hub::Keybindings => "shortcut",
        _ => "",
    }
}

/// Finds what is called by a query that also says what to do with it or what kind of thing it is, as in "remove night
/// profile". All other words must be of its name, and whole but for the last, which may still be typed: those of
/// services and shortcuts are common ones, and those of what plays are of apps, so these must be meant as well.
pub fn things_to_do(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    let about: Vec<&String> = asked.iter().filter(|word| !DOING.contains(&word.as_str())).collect();
    let runs = asked.iter().any(|word| ["start", "stop", "restart"].contains(&word.as_str()));
    let last = asked.last();
    ranked(s, query, |name| {
        let home = words(&format!("{} {}", name.found.hub.label(), kind_of(name.found.hub)));
        let kind = |word: &String| word.chars().count() > 2 && home.iter().any(|of| of.starts_with(word.as_str()));
        let calls = |word: &String| name.all.iter().any(|of| of == word || Some(word) == last && of.starts_with(word));
        let (called, others): (Vec<&String>, Vec<_>) = about.iter().partition(|word| calls(word));
        let plays = name.found.hub == Hub::Sound;
        let common = plays || name.found.is_shortcut() || name.found.is_service() && !runs;
        let fits = called.iter().any(|word| word.chars().count() > 2) && others.iter().all(|word| kind(word));
        // Of "tokyo night" and "night", the first is what is called so.
        (fits && !(common && others.is_empty())).then_some(others.len())
    })
}

/// A query without the words that say that somebody wants to change something, or all of it if it is only those.
pub fn without_asides(query: &str) -> String {
    let about: Vec<&str> = query.split_whitespace().filter(|word| !is_aside(&word.to_lowercase())).collect();
    if about.is_empty() { query.to_string() } else { about.join(" ") }
}

/// What is only done with a thing, and not with a setting.
const ONLY_THINGS: &[&str] = &["disconnect", "eject", "forget", "kill", "quit", "uninstall", "unpair"];

/// Whether a query is sure to be about this. It has its whole name, and either that is of several words, for "tokyo
/// night theme" is about that theme though there is a night light, too, or it is something to do with such things.
pub fn is_named(found: &Found, query: &str) -> bool {
    let asked = plain(query);
    let name = found.thing.as_ref().map(|thing| plain(&thing.name)).unwrap_or_default();
    let sure = name.len() > 1 || asked.iter().any(|word| ONLY_THINGS.contains(&word.as_str()));
    sure && !name.is_empty() && name.iter().all(|word| asked.contains(word))
}

/// Whether an app is meant before all of these pages and settings: it has the words of the query in its name, and
/// they have them only among what they are also called.
pub fn is_app_before(app: &Found, others: &[Found], query: &str) -> bool {
    let asked = plain(query);
    let name = app.thing.as_ref().map(|thing| plain(&thing.name)).unwrap_or_default();
    let says = |found: &Found| {
        let own = plain(found.name());
        asked.iter().any(|asked| own.iter().any(|word| word.starts_with(asked.as_str())))
    };
    let app = app.hub == Hub::Applications && !app.is_all();
    app && !asked.is_empty() && asked.iter().all(|word| name.contains(word)) && !others.iter().any(says)
}

/// Finds what has nearly that name, for a query that finds nothing: with a typo in it, or with more words
/// than the name has, as in "firefox browser".
pub fn things_like(s: &AppState, query: &str) -> Vec<Found> {
    let asked = plain(query);
    let found = ranked(s, query, |name| {
        let fits =
            |asked: &String| name.all.iter().any(|word| word.starts_with(asked.as_str()) || mistyped(asked, word));
        let telling = |word: &String| word.chars().count() >= 3 && !is_aside(word);
        match () {
            () if asked.iter().all(fits) => Some(0),
            () if name.own.iter().all(|word| asked.contains(word)) && name.own.iter().any(telling) => Some(1),
            () => None,
        }
    });
    if found.is_empty() { ranked(s, query, |name| close(&name.own, &asked).then_some(0)) } else { found }
}

/// The options of a menu that have every word of a query, or else have them but for a typo. Whole words come
/// first, then what words begin with, and last what is within them. Of those that fit alike, the ones that are
/// called so come before those that have it among their other names, in the order of the menu. A few letters
/// within a word are only looked for when nothing fits better, or "us" would find Russian too.
pub fn options<'a>(all: &'a [Offered], query: &str) -> Vec<&'a Offered> {
    let query = unaccented(query);
    if query.trim().is_empty() {
        return all.iter().collect();
    }
    let rank = |label: &str, also: &str| {
        let each = query
            .split_whitespace()
            .map(|asked| fitness(label, asked).into_iter().chain(fitness(also, asked).map(|fit| fit + 1)).min());
        // As good as the word that fits worst.
        each.collect::<Option<Vec<_>>>()?.into_iter().max()
    };
    let names: Vec<_> = all.iter().map(|o| (unaccented(&o.label), unaccented(&o.also))).collect();
    let mut found: Vec<_> = all
        .iter()
        .zip(&names)
        .filter_map(|(o, (label, also))| Some(((rank(label, also)?, *label != query.trim()), o)))
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    let short =
        query.split_whitespace().all(|asked| asked.chars().count() <= 3 && asked.chars().all(char::is_alphabetic));
    if short && found.first().is_some_and(|((rank, _), _)| *rank < INSIDE) {
        found.retain(|((rank, _), _)| *rank < INSIDE);
    }
    if found.is_empty() {
        let by = |fits: &dyn Fn(&str, &str) -> bool| -> Vec<_> {
            all.iter().zip(&names).filter(|(_, (label, also))| fits(label, also)).map(|(o, _)| o).collect()
        };
        let mut near = by(&|label, _| nearly(label, &query));
        if near.is_empty() {
            near = by(&|_, also| nearly(also, &query));
        }
        return if near.is_empty() { by(&|label, _| resembles(label, &query)) } else { near };
    }
    found.into_iter().map(|(_, o)| o).collect()
}

/// How little an option fits that has what was typed in the middle of a word.
const INSIDE: usize = 4;

/// How well a word that was typed fits a text, from 0 where that has it as a whole word.
fn fitness(text: &str, asked: &str) -> Option<usize> {
    let edge = |next: Option<char>| !next.is_some_and(char::is_alphanumeric);
    let fits = text.match_indices(asked).map(|(at, _)| {
        match (edge(text[..at].chars().next_back()), edge(text[at + asked.len()..].chars().next())) {
            (true, true) => 0,
            (true, false) => 2,
            (false, _) => INSIDE,
        }
    });
    fits.min()
}

/// Which other name of an option has what was typed, where the one it goes by doesn't: "Mumbai" of Kolkata.
pub fn known_as<'a>(option: &'a Offered, query: &str) -> Option<&'a str> {
    let (label, query) = (unaccented(&option.label), unaccented(query));
    let missing = |asked: &&str| fitness(&label, asked).is_none_or(|fit| fit >= INSIDE);
    let asked: Vec<&str> = query.split_whitespace().filter(missing).collect();
    if asked.is_empty() {
        return None;
    }
    let names = || option.also.split(", ").filter(|name| !name.is_empty());
    let fits = |name: &str| asked.iter().map(|asked| fitness(&unaccented(name), asked)).collect::<Option<Vec<_>>>();
    let whole = asked.join(" ");
    let own = asked.iter().all(|asked| label.contains(asked));
    let best = names()
        .filter_map(|name| Some(((fits(name)?.into_iter().max()?, unaccented(name) != whole), name)))
        .filter(|((fit, _), _)| !own || *fit < INSIDE)
        .min_by_key(|(rank, _)| *rank);
    match best {
        Some((_, name)) => Some(name),
        None if own || nearly(&label, &query) => None,
        None => names().find(|name| nearly(&unaccented(name), &whole)),
    }
}

/// In lower case and without accents, as names are typed on a keyboard that has none.
fn unaccented(text: &str) -> String {
    let plain = |c: char| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ț' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        '’' => '\'',
        '−' => '-',
        _ => c,
    };
    // "İ" becomes two characters in lower case, of which one is only the dot.
    text.to_lowercase().chars().filter(|&c| c != '\u{307}').map(plain).collect()
}

/// Whether a text has every word of a lower-case query, but for a typo in some.
pub fn nearly(text: &str, query: &str) -> bool {
    let slipped =
        |asked: &str| text.split(|c: char| !c.is_alphanumeric()).any(|word| !word.is_empty() && mistyped(asked, word));
    let mut parts = query.split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).peekable();
    parts.peek().is_some() && parts.all(|asked| text.contains(asked) || slipped(asked))
}

fn ranked(s: &AppState, query: &str, rank: impl Fn(&Named) -> Option<usize>) -> Vec<Found> {
    if query.trim().chars().count() < 2 || plain(query).is_empty() {
        return Vec::new();
    }
    let names = names(s);
    let fits = |name: &Named| Some((rank(name)?, name.found.clone()));
    let mut found: Vec<_> = names.all.iter().filter_map(fits).collect();
    found.sort_by_key(|(rank, _)| *rank);
    let (keys, others): (Vec<_>, Vec<_>) = found.into_iter().map(|(_, found)| found).partition(Found::is_shortcut);
    let (services, things): (Vec<_>, Vec<_>) = others.into_iter().partition(Found::is_service);
    let groups = [(things, MOST_THINGS), (keys, MOST_SHORTCUTS), (services, MOST_SERVICES)];
    groups.into_iter().flat_map(|(group, most)| shortened(s, query, group, most)).collect()
}

/// The best of what was found, and after them a way to the rest in each list that has more. It takes the room of one,
/// so where only one is left that is there itself.
fn shortened(s: &AppState, query: &str, mut best: Vec<Found>, most: usize) -> Vec<Found> {
    let rest = best.split_off(most.min(best.len()));
    // A list without a search of its own is looked through by that of another one.
    let home = |found: &Found| {
        let own = found.key.clone()?;
        let other = list_of(found.hub, &own).and_then(|list| list.along);
        Some(other.map_or(own, Into::into))
    };
    // The first that is left of each list, and how many there are.
    let mut cut: Vec<(Found, usize)> = Vec::new();
    for found in rest {
        match cut.iter_mut().find(|(other, _)| home(other) == home(&found)) {
            Some((_, left)) => *left += 1,
            None => cut.push((found, 1)),
        }
    }
    let ways = cut.into_iter().filter_map(|(last, left)| {
        let key = home(&last)?;
        let found = Found { key: Some(key.clone()), ..last.clone() };
        let all = list_of(found.hub, &key).filter(|list| list.find.is_some())?.entries(s);
        if all.len() <= SEARCHED {
            return None;
        }
        let with = searched_with(found.hub, &key).map(|other| other.entries(s)).unwrap_or_default();
        let every: Vec<&Entry> = all.iter().chain(&*with).collect();
        // Its search looks at more than the names, so it is asked how many it has.
        let count = sought_in(&every, &query.trim().to_lowercase()).len();
        let listed = best.iter().filter(|other| home(other) == found.key).count();
        let thing = Thing { place: format!("{key} show all"), name: format!("Show all {count}"), look: Look::All };
        match count.checked_sub(listed)? {
            0 => None,
            1 if left == 1 => Some(last),
            _ => Some(Found { thing: Some(thing), ..found }),
        }
    });
    let ways: Vec<_> = ways.collect();
    best.extend(ways);
    best
}

fn is_aside(word: &str) -> bool {
    ASKING.contains(&word) || ASIDE.contains(&word)
}

/// What makes a question of what is looked for.
const ASKING: &[&str] = &[
    "a", "am", "an", "are", "can", "computer", "did", "do", "does", "gets", "getting", "have", "how", "i", "is", "it",
    "laptop", "many", "much", "my", "pc", "so", "the", "to", "what", "where", "which", "who", "why",
];

/// What says that somebody wants to do something, not what it is about.
const ASIDE: &[&str] = &[
    "add",
    "adjust",
    "and",
    "change",
    "check",
    "choose",
    "config",
    "configuration",
    "configure",
    "disable",
    "edit",
    "enable",
    "for",
    "from",
    "get",
    "make",
    "manager",
    "not",
    "off",
    "now",
    "open",
    "options",
    "preferences",
    "select",
    "set",
    "setting",
    "settings",
    "too",
    "turn",
    "use",
    "with",
    "working",
];

/// The places that have the most telling words of a query, for one that no place has all of: of
/// "change wallpaper" that is the wallpaper. The fewer places have a word, the more it tells.
fn closest(query: &[String]) -> Vec<Found> {
    let mut fits = vec![0.0; PLACES.len()];
    let telling = |word: &&String| word.chars().count() >= 3 && !is_aside(word);
    for asked in query.iter().filter(telling) {
        let has = |words: &[String]| words.iter().any(|word| word.starts_with(asked.as_str()));
        let part = |place: &Place| match () {
            _ if has(&place.label) => 1.0,
            // Of two that fit alike, the one that is called so.
            _ if has(&place.also) => 0.95,
            _ if has(&place.about) => 0.5,
            _ => 0.0,
        };
        let parts: Vec<f64> = PLACES.iter().map(part).collect();
        // Not by as much as it is rarer, or a word in one description would beat two names.
        let rare = (parts.iter().filter(|part| **part > 0.0).count() as f64).sqrt();
        fits.iter_mut().zip(parts).filter(|(_, part)| *part > 0.0).for_each(|(fit, part)| *fit += part / rare);
    }
    let best = fits.iter().copied().fold(0.0, f64::max);
    let mut found: Vec<_> = PLACES.iter().zip(fits).filter(|(_, fit)| *fit > 0.0 && *fit >= best * 0.6).collect();
    // Pages are listed before settings.
    found.sort_by(|(a, x), (b, y)| a.found.key.is_some().cmp(&b.found.key.is_some()).then(y.total_cmp(x)));
    found.into_iter().take(MOST).map(|(place, _)| place.found.clone()).collect()
}

/// "Wi fi" as one word too. Longer parts say enough by themselves, but these begin a lot of words. Only
/// where that makes the beginning of what something is called.
fn joined(words: &[String]) -> Vec<String> {
    let short = |word: &str| word.chars().count() <= 3;
    let known = |start: &str| PLACES.iter().any(|p| p.label.iter().chain(&p.also).any(|word| word.starts_with(start)));
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for word in words {
        match out.last_mut().filter(|last| open && short(last) && short(word) && known(&format!("{last}{word}"))) {
            Some(last) => {
                last.push_str(word);
                open = false;
            }
            None => {
                out.push(word.clone());
                open = true;
            }
        }
    }
    out
}

fn search(query: &[String], means: Means) -> Vec<Found> {
    let named = PLACES.iter().any(|place| {
        place.found.key.is_some() && rank(place, &place.closely, query, means).is_some_and(|rank| rank <= 1)
    });
    let mut found: Vec<_> = PLACES
        .iter()
        .filter_map(|place| {
            // Whole words first: "ai" is what one page is about, and how "airpods" begins.
            let whole = query.iter().all(|asked| place.label.contains(asked) || place.also.contains(asked));
            // Of several, the one that is mostly called so: a "timer" is a reminder before it is a schedule.
            let mostly = matches!(query, [asked] if place.also.first() == Some(asked));
            let about = if named && place.found.key.is_some() { &place.closely } else { &place.about };
            let setting = place.found.key.is_some();
            let exact = setting && is_all_of(&place.label, query);
            Some(((setting, !exact, rank(place, about, query, means)?, !whole, !mostly), &place.found))
        })
        .collect();
    // Pages come first. But a setting that is called just that is what is meant, rather than a page that only tells
    // of it, or that it is on.
    let exact: Vec<Hub> = found.iter().filter(|((_, no, ..), _)| !no).map(|(_, found)| found.hub).collect();
    let page_first = |place: &Place| {
        let all = |words: &[String]| query.iter().all(|asked| words.iter().any(|word| means(asked, word)));
        place.found.key.is_none()
            && (all(&place.label) || all(&place.also) && !exact.contains(&place.found.hub))
            && found.iter().any(|(_, found)| **found == place.found)
    };
    let settings_first = !exact.is_empty() && !PLACES.iter().any(page_first);
    found.sort_by_key(|((setting, no, fit, part, other), _)| (*setting != settings_first, *no, *fit, *part, *other));
    // The list that a page is all about, by the same name, is no other place.
    let pages: Vec<_> = found.iter().filter(|(_, found)| found.key.is_none()).map(|(_, found)| found.hub).collect();
    let its_list = |found: &Found| {
        found.key.as_ref().is_some_and(|key| key.starts_with("list ")) && found.label == found.hub.label()
    };
    found.retain(|(_, found)| !(its_list(found) && pages.contains(&found.hub)));
    let pages = found.iter().filter(|(_, found)| found.key.is_none()).count();
    found.into_iter().take(pages + MOST).map(|(_, found)| found.clone()).collect()
}

/// What a page is found by when its name doesn't say so: what its description lists that has a word of the
/// query which isn't in the name, or else all of the description, as for "earbuds". It is no longer than
/// `fits` allows, if one of the two isn't.
pub fn told_by(hub: Hub, query: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    let query = telling(query);
    let unsaid: Vec<&str> = query.split_whitespace().filter(|word| marks(hub.label(), word, 3).is_empty()).collect();
    if unsaid.is_empty() {
        return None;
    }
    let whole = hub.description();
    let listed = whole.trim_end_matches('.').split(", ").map(|part| part.trim_start_matches("and "));
    let has = |part: &&str| unsaid.iter().any(|word| !marks(part, word, 5).is_empty());
    // Of "Installed packages and updates" one of the two.
    let half = |part: &'static str| if fits(part) { part } else { part.split(" and ").find(has).unwrap_or(part) };
    let part = listed.into_iter().find(has).map(half);
    Some(match part {
        Some(part) if !fits(whole) => super::words::capital(part),
        _ => whole.into(),
    })
}

/// What a setting is found by when neither its name nor its place says so: the sentence below its name that has
/// a word of the query, and as many of its words around that one as `fits` allows.
pub fn found_in(found: &Found, query: &str, fits: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let key = found.key.as_ref().filter(|_| found.thing.is_none())?;
    let has = |text: &str, word: &str| !marks(text, word, 5).is_empty();
    let query = telling(query);
    let around = [found.name(), found.section, found.hub.label()];
    let mut unsaid = query.split_whitespace().filter(|word| !around.iter().any(|text| has(text, word)));
    let hint = what_it_is(hint_of(found.hub, key));
    let (sentence, asked) = unsaid.find_map(|word| Some((hint.split(". ").find(|part| has(part, word))?, word)))?;
    let sentence = sentence.trim().trim_end_matches('.');
    let words: Vec<&str> = sentence.split(' ').collect();
    let at = words.iter().position(|word| has(word, asked))?;
    let part = |from: usize, to: usize| {
        let [before, after] = [from > 0, to < words.len()].map(|cut| if cut { "…" } else { "" });
        let part = words[from..to].join(" ");
        format!("{before}{}{after}", if to < words.len() { part.trim_end_matches(',') } else { &part })
    };
    // From as far before it as there is room for, on to as far after it.
    let from = (0..=at).find(|&from| fits(&part(from, at + 1)))?;
    let to = (at + 1..=words.len()).rev().find(|&to| fits(&part(from, to)))?;
    Some((part(from, to), sentence.to_string()))
}

/// The words of a query that can say why something was found. In "how do I change my wallpaper" the first three
/// only ask, and "do" is in "dock" too. With nothing else, they are what is looked for.
pub fn telling(query: &str) -> String {
    let tells = |word: &&str| !word.is_empty() && !ASKING.contains(&word.to_lowercase().as_str());
    let words: Vec<&str> = query.split_whitespace().map(|word| word.trim_end_matches('?')).filter(tells).collect();
    if words.is_empty() { query.to_string() } else { words.join(" ") }
}

/// Where the words of a query are in a name, as byte ranges from first to last: where a word starts
/// with one, or else in the middle of a word, if they have `least` letters. "wifi" is in "Wi-Fi" too.
pub fn marks(name: &str, query: &str, least: usize) -> Vec<(usize, usize)> {
    // Of the same length, which `to_lowercase` may not be.
    let name = name.to_ascii_lowercase();
    let find = |asked: &str| {
        let all: Vec<usize> = name.match_indices(asked).map(|(at, _)| at).collect();
        let starts = |at: &&usize| !name[..**at].ends_with(char::is_alphanumeric);
        let at = all.iter().find(starts).or(all.first().filter(|_| asked.len() >= least));
        at.map(|at| (*at, at + asked.len())).or_else(|| run_together(&name, asked))
    };
    let mut marks: Vec<_> = query.to_lowercase().split_whitespace().filter_map(find).collect();
    marks.sort();
    marks.dedup_by(|next, last| {
        let meet = next.0 <= last.1;
        if meet {
            last.1 = last.1.max(next.1);
        }
        meet
    });
    marks
}

/// Where a name has `asked` from the start of a word on, but for the spaces and signs in between.
fn run_together(name: &str, asked: &str) -> Option<(usize, usize)> {
    // Less than this is no word that goes on in the next.
    if asked.chars().count() < 3 {
        return None;
    }
    let starts = name.char_indices().filter(|(at, _)| !name[..*at].ends_with(char::is_alphanumeric));
    starts.filter(|(_, c)| c.is_alphanumeric()).find_map(|(from, _)| {
        let mut letters = name[from..].char_indices().filter(|(_, c)| c.is_alphanumeric());
        let mut end = from;
        asked
            .chars()
            .all(|want| {
                letters.next().is_some_and(|(at, c)| {
                    end = from + at + c.len_utf8();
                    c == want
                })
            })
            .then_some((from, end))
    })
}

/// Whether a query is a whole name, though its words may still be typed. Two letters are of too many.
fn is_all_of(name: &[String], query: &[String]) -> bool {
    let long = query.iter().any(|asked| asked.chars().count() > 2);
    long && name.len() == query.len() && query.iter().zip(name).all(|(asked, word)| word.starts_with(asked.as_str()))
}

/// How well a place fits, from 0. None when it doesn't.
fn rank(place: &Place, about: &Vec<String>, query: &[String], means: Means) -> Option<usize> {
    let has = |among: &[&Vec<String>], asked: &String| among.iter().any(|words| words.iter().any(|w| means(asked, w)));
    let all = |among: &[&Vec<String>]| query.iter().all(|asked| has(among, asked));
    let Place { label, also, page, .. } = place;
    // "Themes" is the theme before what else has themes in its name.
    let is = |(asked, word): (&String, &String)| asked == word || asked.strip_suffix('s') == Some(word);
    if label.len() == query.len() && query.iter().zip(label).all(is) {
        return Some(0);
    }
    if label.first().is_some_and(|first| means(&query[0], first)) && all(&[label]) {
        return Some(0);
    }
    let own = [label, also, about];
    // "Window border" is the border before what else there is of windows and borders.
    let said = plain(place.found.label).iter().all(|word| query.iter().any(|asked| means(asked, word)));
    if said && place.found.key.is_some() && all(&[label, also, page]) {
        return Some(0);
    }
    (1..=3).find(|&n| all(&own[..n])).or_else(|| {
        (all(&[label, also, about, page]) && query.iter().any(|asked| has(&[label, also], asked))).then_some(4)
    })
}

/// Finds what is called what is asked for but for a letter near the start of a word, or in a short one. Only
/// names are looked at: among all that is told of them, some word is always close.
fn misspelled(query: &str) -> Vec<Found> {
    let query = whole(query);
    let means: Means = |asked, word| word.starts_with(asked) || slipped(asked, word);
    let called =
        |place: &&Place| query.iter().all(|asked| place.label.iter().chain(&place.also).any(|word| means(asked, word)));
    let named: Vec<_> = PLACES.iter().filter(called).map(|place| &place.found).collect();
    let mut found = if named.is_empty() { Vec::new() } else { search(&query, means) };
    found.retain(|found| named.contains(&found));
    found
}

/// Whether a name has every word of a query but for a slip near the start of some, which `nearly` doesn't
/// forgive.
pub fn resembles(name: &str, query: &str) -> bool {
    close(&plain(name), &plain(query))
}

/// The same of their words. There are a lot of names, and to a short word one is always close.
fn close(name: &[String], asked: &[String]) -> bool {
    let near = |asked: &str, word: &str| asked.chars().count() >= 5 && slipped(asked, word);
    let has = |asked: &String| name.iter().any(|word| word.starts_with(asked.as_str()) || near(asked, word));
    !asked.is_empty() && asked.iter().all(has)
}

/// Whether `asked` is the start of `word`, or all of it if it is short, but for one slip anywhere: a letter
/// left out, two swapped, or in longer words one too many or a wrong one. A wrong one says the least, or
/// "printer" would be a pointer.
fn slipped(asked: &str, word: &str) -> bool {
    let (asked, word): (Vec<_>, Vec<_>) = (asked.chars().collect(), word.chars().collect());
    let long = asked.len();
    let at = asked.iter().zip(&word).take_while(|(a, b)| a == b).count();
    if long < 4 || at == long || at == word.len() || at == 0 && long < 6 {
        return false;
    }
    let (rest, left) = (&asked[at..], &word[at..]);
    let fits = |rest: &[char], left: &[char]| if long < 5 { left == rest } else { left.starts_with(rest) };
    let swapped =
        matches!((rest, left), ([a, b, rest @ ..], [c, d, left @ ..]) if a == d && b == c && fits(rest, left));
    fits(rest, &left[1..])
        || swapped
        || long >= 6 && fits(&rest[1..], left)
        || long >= 8 && fits(&rest[1..], &left[1..])
}

/// Whether `asked` is the start of `word` but for one letter that is wrong, missing or too many,
/// or two that are swapped. The first two letters are right, or "printer" would be a pointer.
fn mistyped(asked: &str, word: &str) -> bool {
    // In a short word, one letter is too much of it.
    if asked.len() < 5 || !asked.chars().take(2).eq(word.chars().take(2)) {
        return false;
    }
    let (asked, word): (Vec<_>, Vec<_>) = (asked.chars().collect(), word.chars().collect());
    let at = asked.iter().zip(&word).take_while(|(a, b)| a == b).count();
    let (rest, left) = (&asked[at..], &word[at..]);
    let starts = |rest: &[char], left: &[char]| left.starts_with(rest);
    match (rest, left) {
        ([], _) => true,
        (_, []) => rest.len() == 1,
        ([_, a @ ..], [_, b @ ..]) => {
            starts(a, b)
                || starts(rest, b)
                || starts(a, left)
                || matches!((rest, left), ([a, b, rest @ ..], [c, d, left @ ..]) if a == d && b == c && starts(rest, left))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for (asked, word) in [
            ("vlouem", "volume"),
            ("volt", "volume"),
            ("printer", "pointer"),
            ("volumes on", "volume"),
            ("window", "wide"),
        ] {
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
            assert!(
                find(query).iter().take(3).any(|f| (f.hub, f.label) == (hub, label)),
                "{query}: {:?}",
                first(query)
            );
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
}
