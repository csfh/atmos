use rune::El;

use crate::state::{AppState, Hub};
use crate::theme::Paint;
use crate::ui::components::{action_row, link_row, page, section, toggle_row, unreported_row, value_row};

fn reload(s: &mut AppState) {
    s.backend_connected = false;
    crate::backend::load_into(s);
    let connected = s.backend_connected;
    s.set_status(if connected { "Reloaded settings" } else { "atmosd did not answer" });
}

pub fn system(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::System,
        [
            section(
                p,
                "sys-opts",
                "Maintenance",
                vec![
                    toggle_row(
                        p,
                        "sys-auto",
                        "Automatic updates",
                        "Keep Omarchy and its packages current.",
                        s.settings.auto_update,
                        flip!(auto_update, "autoUpdate"),
                    ),
                    action_row(p, "sys-reload", "Settings", "Read every setting from atmosd again.", "Reload", reload),
                ],
            ),
            section(p, "sys-more", "Related", vec![link_row(p, Hub::Hardware), link_row(p, Hub::Services)]),
        ],
    )
}

pub fn tweaks(p: Paint) -> El {
    page(p, Hub::Tweaks, [section(p, "twk-list", "Kernel", vec![unreported_row(p, "twk-swap", "Swappiness")])])
}

pub fn omafile(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Omafile,
        [section(
            p,
            "oma-opts",
            "Document",
            vec![
                value_row(p, "oma-theme", "Theme", s.settings.theme.clone()),
                value_row(p, "oma-export", "Export", "Not available yet"),
            ],
        )],
    )
}

pub fn accounts(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Accounts,
        [section(
            p,
            "acc-info",
            "Identity",
            vec![
                value_row(p, "acc-user", "User", s.settings.user.clone()),
                value_row(p, "acc-host", "Hostname", s.settings.hostname.clone()),
            ],
        )],
    )
}

pub fn security(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Security,
        [section(
            p,
            "sec-opts",
            "Access",
            vec![
                toggle_row(
                    p,
                    "sec-fw",
                    "Firewall",
                    "Refuse incoming connections you have not allowed.",
                    s.settings.firewall_enabled,
                    flip!(firewall_enabled, "firewallEnabled"),
                ),
                toggle_row(
                    p,
                    "sec-ssh",
                    "SSH server",
                    "Let other machines sign in to this one.",
                    s.settings.ssh_enabled,
                    flip!(ssh_enabled, "sshEnabled"),
                ),
            ],
        )],
    )
}

pub fn services(s: &AppState, p: Paint) -> El {
    let atmosd = if s.backend_connected { "Answering" } else { "Not running" };
    page(
        p,
        Hub::Services,
        [section(
            p,
            "svc-list",
            "Services",
            vec![value_row(p, "svc-atmosd", "atmosd", atmosd), unreported_row(p, "svc-units", "systemd units")],
        )],
    )
}
