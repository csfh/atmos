//! The pages in the group Desktop of the sidebar.

use super::{KEEP_OPEN, KEEP_OPEN_ON, MOVE_APPS};
use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::pages::Columns::Switches;
use crate::pages::buttons::run;
use crate::pages::section::set;
use crate::pages::tables::list;
use crate::pages::{Drawing, Item, lists};
use crate::state::{Asks, Field};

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
    "Display hardware" [
        Item::Note("The same settings as in the menu of the display, sent to it through the cable."),
        list(&[M::DisplaysControls], lists::display_controls, "No display that takes settings from the machine").item(),
    ]
    "Related" [Item::Link(Hub::Workspaces), Item::Link(Hub::Film)]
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
        set(M::WindowsBlurStyle, "Blur style", "What the glass looks like."),
        set(M::WindowsShadow, "Shadows", ""),
        set(M::WindowsDimInactive, "Dim other windows", "Darkens every window except the active one."),
        set(M::WindowsInactiveOpacity, "Opacity of other windows", "100% is fully opaque."),
    ]
    "Moving and resizing" [
        set(M::WindowsResizeOnBorder, "Resize by the border", "Drag the edge of a window to resize it."),
        set(M::WindowsSnap, "Snap floating windows", "To each other and to the edges of the screen."),
        set(M::WindowsWobble, "Wobbly windows", "Windows bend while you move them."),
        set(M::WindowsMotionBlur, "Motion blur", "Blurs windows while they move."),
    ]
    "Games" [set(M::WindowsTearing, "Allow tearing", "Games that ask for it have less delay, but the picture can tear.")]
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
        set(M::WorkspacesMovePointer, "Move the pointer along", "To the window that was last active on the workspace."),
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
            .fields(&[Field::new("time", "Time").example("30 min or 14:30"), Field::new("message", "Message").optional().example("Check the oven")]).item(),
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
