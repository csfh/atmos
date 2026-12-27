package drawings

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// IconSets are the sets of app icons, each with a few of its icons.
func IconSets(m machine.Machine) any {
	const setting, table = "appearance.icons", "appearance.icon_sets"
	out := Gallery{
		Setting: setting, Label: "App icons",
		Below: "Original keeps the icons that apps come with. Your own sets are in `~/.config/omarchy/icons`.",
	}
	now, _ := m.Text(setting)
	sets := m.Reading(setting).Options
	switch {
	case pending(m, setting):
		out.Reading = true
		return out
	case len(sets) == 0:
		out.None, out.Below = none(m, "No icon sets", setting), ""
		return out
	}
	for _, set := range sets {
		choice := Choice{
			Key: "icon-set-" + set.Value, Name: set.Label, Value: set.Value, On: set.Value == now, Waits: pending(m, table),
		}
		named := func(r metric.Row) bool { return r.Text("name") == set.Value }
		if at := slices.IndexFunc(m.Rows(table), named); at >= 0 {
			looks := m.Rows(table)[at]
			choice.Icons, _ = looks["examples"].([]string)
			if looks.Flag("own") && !choice.On { // the one in use stays
				does := view.Run("appearance.remove_icon_set", view.Args{"name": set.Value}, set.Value)
				choice.Removes = removes("icon set", set.Label, "The icon set's folder is moved to the trash.", does)
			}
		}
		out.Choices = append(out.Choices, choice)
	}
	return out
}
