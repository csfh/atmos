use rune::El;

use crate::state::{AppState, Hub};
use crate::theme::Paint;
use crate::ui::components::{Choice, choice_row, page, section, unreported_row, value_row};

const BROWSERS: &[Choice] = &[("chromium", "Chromium"), ("firefox", "Firefox"), ("brave", "Brave"), ("zen", "Zen")];
const TERMINALS: &[Choice] = &[("ghostty", "Ghostty"), ("alacritty", "Alacritty"), ("kitty", "Kitty"), ("foot", "Foot")];
const EDITORS: &[Choice] = &[("nvim", "Neovim"), ("helix", "Helix"), ("code", "VS Code"), ("zed", "Zed")];

pub fn defaults(s: &AppState, p: Paint) -> El {
    let set = &s.settings;
    page(
        p,
        Hub::Defaults,
        [section(
            p,
            "def-apps",
            "Open with",
            vec![
                choice_row(p, "def-browser", "Browser", "", BROWSERS, &set.default_browser, pick!(default_browser, "defaultBrowser")),
                choice_row(p, "def-term", "Terminal", "", TERMINALS, &set.default_terminal, pick!(default_terminal, "defaultTerminal")),
                choice_row(p, "def-editor", "Editor", "", EDITORS, &set.default_editor, pick!(default_editor, "defaultEditor")),
            ],
        )],
    )
}

pub fn agentic(s: &AppState, p: Paint) -> El {
    page(
        p,
        Hub::Agentic,
        [section(
            p,
            "ag-mcp",
            "Backend",
            vec![
                value_row(p, "ag-backend", "atmosd version", s.backend_version.clone()),
                value_row(p, "ag-transport", "Transport", "NDJSON over stdio"),
                unreported_row(p, "ag-agents", "Connected agents"),
            ],
        )],
    )
}

pub fn applications(p: Paint) -> El {
    page(
        p,
        Hub::Applications,
        [section(
            p,
            "apps-list",
            "Desktop entries",
            vec![
                value_row(p, "apps-dir", "Your entries", "~/.local/share/applications"),
                unreported_row(p, "apps-installed", "Installed apps"),
            ],
        )],
    )
}

pub fn software(p: Paint) -> El {
    page(
        p,
        Hub::Software,
        [section(
            p,
            "sw-mgr",
            "Packages",
            vec![unreported_row(p, "sw-installed", "Installed packages"), unreported_row(p, "sw-updates", "Available updates")],
        )],
    )
}

pub fn hooks(p: Paint) -> El {
    page(
        p,
        Hub::Hooks,
        [section(
            p,
            "hk-dir",
            "Scripts",
            vec![
                value_row(p, "hk-path", "Folder", "~/.config/omarchy/hooks"),
                unreported_row(p, "hk-list", "Installed hooks"),
            ],
        )],
    )
}
