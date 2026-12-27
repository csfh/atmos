package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Themes are the installed themes, each in its own colors.
func Themes(m machine.Machine) any {
	const setting, table = "appearance.theme", "appearance.themes"
	out := Gallery{Setting: setting, Label: "Theme"}
	now, _ := m.Text(setting)
	switch all := m.Rows(table); {
	case pending(m, setting, table):
		out.Reading = true
		return out
	case len(all) == 0 || now == "":
		out.None = none(m, "No themes", table, setting)
		return out
	}
	// One that was removed while it was in use still colors the desktop. Another can be picked.
	out.Above = "The current theme, " + now + ", is no longer installed."
	for _, theme := range m.Rows(table) {
		slug, name := theme.Text("slug"), theme.Text("name")
		choice := Choice{Key: "theme-" + slug, Name: name, Value: slug, On: slug == now, Colors: colorsOf(theme)}
		if choice.On {
			out.Above = ""
		} else if theme.Flag("own") { // the one in use stays
			does := view.Run("appearance.remove_theme", view.Args{"slug": slug}, slug)
			choice.Removes = removes("theme", name, "The theme's folder is moved to the trash.", does)
		}
		out.Choices = append(out.Choices, choice)
	}
	return out
}

func colorsOf(theme metric.Row) *view.Colors {
	return &view.Colors{
		Dark: theme.Flag("dark"), Accent: theme.Text("accent"),
		Background: theme.Text("background"), Foreground: theme.Text("foreground"),
	}
}

// themed are the colors of the theme in use. It is nil while they aren't known, and for a theme that was removed.
func themed(m machine.Machine) *view.Colors {
	now, _ := m.Text("appearance.theme")
	for _, theme := range m.Rows("appearance.themes") {
		if theme.Text("slug") == now {
			return colorsOf(theme)
		}
	}
	return nil
}
