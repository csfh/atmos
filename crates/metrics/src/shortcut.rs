//! The shortcuts that work anywhere in the window.

// Generated from backend/internal/rows/window_shortcuts.go by `just build`. Do not edit.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shortcut {
    /// Search settings.
    Search,
    /// Search the list on the page.
    SearchList,
    /// Next page.
    NextPage,
    /// Previous page.
    PreviousPage,
    /// Back.
    Back,
    /// Forward.
    Forward,
    /// Collapse or expand the sidebar.
    Sidebar,
    /// Add or remove a favorite page.
    Favorite,
    /// Show keyboard shortcuts.
    Shortcuts,
    /// Keep a change that needs confirming.
    Keep,
    /// Undo the last change.
    Undo,
    /// Redo the last change.
    Redo,
}

impl Shortcut {
    pub const ALL: &'static [Shortcut] = &[
        Shortcut::Search,
        Shortcut::SearchList,
        Shortcut::NextPage,
        Shortcut::PreviousPage,
        Shortcut::Back,
        Shortcut::Forward,
        Shortcut::Sidebar,
        Shortcut::Favorite,
        Shortcut::Shortcuts,
        Shortcut::Keep,
        Shortcut::Undo,
        Shortcut::Redo,
    ];

    /// Its keys, as they are told: "Alt + Left".
    pub fn keys(self) -> &'static str {
        match self {
            Shortcut::Search => "/",
            Shortcut::SearchList => "Ctrl + F",
            Shortcut::NextPage => "Ctrl + J",
            Shortcut::PreviousPage => "Ctrl + K",
            Shortcut::Back => "Alt + Left",
            Shortcut::Forward => "Alt + Right",
            Shortcut::Sidebar => "Ctrl + B",
            Shortcut::Favorite => "Ctrl + D",
            Shortcut::Shortcuts => "Ctrl + /",
            Shortcut::Keep => "Ctrl + Enter",
            Shortcut::Undo => "Ctrl + Z",
            Shortcut::Redo => "Ctrl + Shift + Z",
        }
    }
}
