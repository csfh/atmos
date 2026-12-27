package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var windowsPage = Page{
	Slug: "windows", Group: Desktop, Label: "Windows",
	About: "Gaps, borders, corners, blur, and tiling.",
	Sections: []Section{
		{"Preview", []Item{
			draw(windows, desktopMetrics...),
		}},
		{"Gaps, borders, and corners", []Item{
			set("windows.no_gaps", "Remove gaps and borders", "Also makes corners sharp, like Omarchy's shortcut for window gaps."),
			set("windows.gaps_in", "Inner gaps", "Space between windows."),
			set("windows.gaps_out", "Outer gaps", "Space between windows and the screen edge."),
			set("windows.border", "Border", "Thickness of the window outline."),
			set("windows.corners", "Corners", ""),
		}},
		{"Layout and effects", []Item{
			set("windows.layout", "Tiling layout", "Dwindle splits the space in half. Scrolling puts windows in a row."),
			set("windows.single_square", "Keep a single window square", "A window that is alone doesn't fill the width of a wide screen."),
			set("windows.animations", "Animations", "Animates windows, menus, and the bar. Turning this off can also turn off blur and shadows."),
			set("windows.transparency", "Window transparency", "Transparent is subtle. Glassy blurs what is behind."),
			set("windows.blur", "Blur", "Blurs what shows through windows."),
			set("windows.blur_size", "Blur strength", "How strongly the background is blurred."),
			set("windows.blur_style", "Blur style", "What the glass looks like."),
			set("windows.shadow", "Shadows", ""),
			set("windows.dim_inactive", "Dim other windows", "Darkens every window except the active one."),
			set("windows.inactive_opacity", "Opacity of other windows", "100% is fully opaque."),
		}},
		{"Moving and resizing", []Item{
			set("windows.resize_on_border", "Resize by the border", "Drag the edge of a window to resize it."),
			set("windows.snap", "Snap floating windows", "To each other and to the edges of the screen."),
			set("windows.wobble", "Wobbly windows", "Windows bend while you move them."),
			set("windows.motion_blur", "Motion blur", "Blurs windows while they move."),
		}},
		{"Games", []Item{
			set("windows.tearing", "Allow tearing", "Games that ask for it have less delay, but the picture can tear."),
		}},
		{"Tiling layout for each workspace", []Item{
			note("Default is the tiling layout chosen above."),
			list(rows.Layouts, "No workspaces", "workspaces.layouts"),
		}},
		{"Related", []Item{
			link("workspaces"),
			link("accessibility"),
		}},
	},
}
