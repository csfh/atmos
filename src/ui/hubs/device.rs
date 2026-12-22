use rune::tok::space;
use rune::{El, col, icon, row, text};

use crate::metrics::{BluetoothDevicesRow, Metric, State, Unit};
use crate::state::{AppState, Hub};
use crate::theme::{Paint, radius, type_};
use crate::ui::components::{
    Num, block, card, gigabytes, grid, link_row, metric_row, metric_text, metric_tile, note_row, page, section,
    slider_row, stat_tile, toggle_row, toggle_tile, unreported_row, value_row,
};
use crate::ui::icons;

const READ_ONLY: &str = "Shown as the system reports it. Atmos can't change this yet.";

/// `90 s`, then minutes once they are whole.
fn duration(v: f32) -> String {
    let secs = v.round() as i32;
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m}m {s}s"),
    }
}

static DIM: Num = whole!(idle_dim_sec, "idleDimSec", "Dim the screen", "", 30..=1800 by 30, duration);
static LOCK: Num = whole!(idle_lock_sec, "idleLockSec", "Lock the session", "", 60..=3600 by 30, duration);
static SUSPEND: Num = whole!(idle_suspend_sec, "idleSuspendSec", "Suspend", "", 120..=7200 by 60, duration);

pub fn sound(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Sound,
        [
            section(
                p,
                "snd-out",
                "Output",
                vec![
                    metric_row(p, s, "snd-volume", "Volume", Metric::AudioVolume),
                    metric_row(p, s, "snd-mute", "Mute", Metric::AudioMuted),
                    note_row(p, "snd-note", READ_ONLY),
                ],
            ),
            section(
                p,
                "snd-in",
                "Microphone",
                vec![metric_row(p, s, "snd-mic", "Mute microphone", Metric::AudioMicrophoneMuted)],
            ),
        ],
    )
}

pub fn capture(p: Paint) -> El {
    page(
        p,
        Hub::Capture,
        [section(
            p,
            "cap-opts",
            "Defaults",
            vec![unreported_row(p, "cap-dir", "Save folder"), unreported_row(p, "cap-fmt", "Format")],
        )],
    )
}

pub fn hardware(s: &AppState, p: Paint) -> El {
    if !s.backend_connected {
        let rows = vec![value_row(p, "hw-offline", "Hardware details", "atmosd is not running")];
        return page(p, Hub::Hardware, [section(p, "hw-sys", "Machine", rows)]);
    }
    let host = &s.host;
    let arch = match host.arch.as_str() {
        "amd64" => "x86_64",
        "arm64" => "aarch64",
        other => other,
    };
    let hero = card(p).key("hw-hero").child(
        row()
            .key("hero")
            .padding(18.0)
            .gap(18.0)
            .center_y()
            .child(
                row()
                    .key("machine")
                    .size(56.0, 56.0)
                    .center()
                    .radius(radius::CARD)
                    .fill(p.t.control_track)
                    .a11y_hidden()
                    .child(icon(&icons::DISPLAYS, 28.0).key("glyph").color(p.accent_text)),
            )
            .child(
                col()
                    .key("identity")
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(space::S1)
                    .child(text(host.hostname.clone()).key("hostname").font(type_::HEADING).color(p.t.text).truncate())
                    .child(
                        text(format!("Linux {} on {arch}", host.kernel_release()))
                            .key("summary")
                            .font(type_::BODY)
                            .color(p.t.text_secondary)
                            .truncate(),
                    ),
            ),
    );
    let specs = grid(
        "hw-specs",
        3,
        [
            stat_tile(p, "hw-cpu", "Processor", host.cpus.to_string(), "Logical threads", None),
            stat_tile(p, "hw-mem", "Memory", gigabytes(s.live.mem_total_mb), "Usable by the system", None),
            stat_tile(p, "hw-up", "Uptime", s.live.uptime_label(), "Since the last boot", None),
        ],
    );
    page(
        p,
        Hub::Hardware,
        [
            col().key("hw-overview").w_full().gap(space::S3).child(hero).child(specs),
            section(
                p,
                "hw-sys",
                "System",
                vec![
                    metric_row(p, s, "hw-model", "Model", Metric::HardwareModel),
                    metric_row(p, s, "hw-bios", "Firmware", Metric::HardwareBios),
                    value_row(p, "hw-host", "Hostname", host.hostname.clone()),
                    value_row(p, "hw-os", "Operating system", host.os.clone()),
                    value_row(p, "hw-arch", "Architecture", arch),
                    value_row(p, "hw-kernel", "Kernel", host.kernel_release()),
                ],
            ),
            section(p, "hw-more", "Related", vec![link_row(p, Hub::Drivers), link_row(p, Hub::Disks)]),
        ],
    )
}

pub fn drivers(p: Paint) -> El {
    page(
        p,
        Hub::Drivers,
        [section(
            p,
            "drv-status",
            "Status",
            vec![unreported_row(p, "drv-gpu", "Graphics"), unreported_row(p, "drv-fw", "Firmware updates")],
        )],
    )
}

pub fn disks(p: Paint) -> El {
    page(p, Hub::Disks, [section(p, "dsk-list", "Mounts", vec![unreported_row(p, "dsk-mounts", "Mounted disks")])])
}

pub fn network(s: &AppState, p: Paint) -> El {
    let set = &s.settings;
    let radios = [
        toggle_tile(p, "net-wifi", &icons::NETWORK, "Wi-Fi", set.wifi_enabled, flip!(wifi_enabled, "wifiEnabled")),
        metric_tile(p, s, "net-bluetooth", &icons::BLUETOOTH, "Bluetooth", Metric::BluetoothPowered),
    ];
    page(
        p,
        Hub::Network,
        [
            block(p, "net-radios", "Wireless", grid("radios", 2, radios)),
            section(
                p,
                "net-connection",
                "Connection",
                vec![
                    value_row(p, "net-host", "Hostname", set.hostname.clone()),
                    unreported_row(p, "net-address", "Address"),
                    unreported_row(p, "net-dns", "DNS"),
                    unreported_row(p, "net-vpn", "VPN"),
                ],
            ),
            section(
                p,
                "net-access",
                "Access",
                vec![
                    toggle_row(
                        p,
                        "net-fw",
                        "Firewall",
                        "Refuse incoming connections you have not allowed.",
                        set.firewall_enabled,
                        flip!(firewall_enabled, "firewallEnabled"),
                    ),
                    toggle_row(
                        p,
                        "net-ssh",
                        "SSH server",
                        "Let other machines sign in to this one.",
                        set.ssh_enabled,
                        flip!(ssh_enabled, "sshEnabled"),
                    ),
                ],
            ),
        ],
    )
}

pub fn bluetooth(s: &AppState, p: Paint) -> El {
    let devices = s.metrics.table::<BluetoothDevicesRow>();
    let rows = if devices.is_empty() {
        let (known, _) = metric_text(s, Metric::BluetoothDevices, |_| String::new());
        let none = s.metrics.get(Metric::BluetoothDevices).state == State::Ok;
        vec![value_row(p, "bt-paired", "Paired devices", if none { "None".into() } else { known })]
    } else {
        devices
            .iter()
            .map(|d| {
                let state = if d.connected { "Connected" } else { "Not connected" };
                let battery = d.battery.map(|b| format!(", {} battery", Unit::Percent.format(b))).unwrap_or_default();
                value_row(p, &format!("bt-{}", d.address), &d.name, format!("{state}{battery}"))
            })
            .collect()
    };
    page(
        p,
        Hub::Bluetooth,
        [
            section(
                p,
                "bt-opts",
                "Adapter",
                vec![
                    metric_row(p, s, "bt-en", "Bluetooth", Metric::BluetoothPowered),
                    note_row(p, "bt-note", READ_ONLY),
                ],
            ),
            section(p, "bt-list", "Devices", rows),
        ],
    )
}

/// The profile as the page names it.
pub fn power_profile(p: Paint, s: &AppState, key: &str) -> El {
    let name = |id: &str| match id {
        "power-saver" => "Saver".to_string(),
        "balanced" => "Balanced".to_string(),
        "performance" => "Performance".to_string(),
        other => other.to_string(),
    };
    let (value, _) = metric_text(s, Metric::PowerProfile, |v| name(&Metric::PowerProfile.format(v)));
    value_row(p, key, "Power profile", value)
}

pub fn power(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Power,
        [
            section(p, "pwr-opts", "Profile", vec![power_profile(p, s, "pwr-prof"), note_row(p, "pwr-note", READ_ONLY)]),
            section(p, "pwr-more", "Related", vec![link_row(p, Hub::Idle)]),
        ],
    )
}

pub fn idle(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Idle,
        [section(p, "idle-opts", "After no activity for", [&DIM, &LOCK, &SUSPEND].map(|n| slider_row(p, s, n)).into())],
    )
}
