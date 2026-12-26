//! The pages in the group Input of the sidebar.

use super::{BY_KEYS, COMPOSE, NO_COMPOSE};
use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::pages::buttons::run;
use crate::pages::section::set;
use crate::pages::tables::list;
use crate::pages::{Item, lists};
use crate::state::Field;

page! { INPUT
    "Pointer" [
        set(M::InputSensitivity, "Pointer speed", "0 is the default speed."),
        set(M::InputAcceleration, "Pointer acceleration", "Flat ignores how fast you move the mouse."),
        set(M::InputNaturalScroll, "Natural scrolling", "Content moves in the same direction as your fingers, like on a phone."),
        set(M::InputScrollFactor, "Scroll distance", ""),
        set(M::InputLeftHanded, "Left-handed mouse", "Swaps the left and right mouse buttons. Asks you to confirm."),
        set(M::InputScrollMethod, "Scroll with", "Automatic is the wheel of a mouse, and two fingers on a touchpad."),
        set(M::InputScrollButton, "Button to scroll with", "Hold it and move the pointer."),
        set(M::InputMiddleClickPaste, "Paste with the middle button", "Pastes the text that you selected last."),
        set(M::InputFocus, "Active window", "Which window you type in."),
        set(M::InputHidePointer, "Hide the pointer after", "When it hasn't moved for this long."),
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
