package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Profiles are the saved profiles of settings. The one in use says so, and the others can be used, updated and removed.
// Would is what changing these settings is called: only the pages know their names.
func Profiles(would func(settings []string) string) func(machine.Machine) []view.Entry {
	return func(m machine.Machine) []view.Entry {
		return each(m, "profiles.saved", func(r metric.Row) view.Entry { return profile(r, would) })
	}
}

func profile(r metric.Row, would func(settings []string) string) view.Entry {
	name := r.Text("name")
	differs, _ := r["differs"].([]string)
	entry := view.Entry{Key: name, Title: name, Detail: view.Details(holds(r.Number("settings")))}
	if len(differs) > 0 {
		entry.Detail = view.Details(would(differs))
	}
	call := func(action string) view.Call { return view.Run(action, view.Args{"name": name}, name) }
	// Its name alone could be anything: "Remove Work?"
	asks := func(verb, action, says string) view.Button {
		b := confirmed(verb, says, call(action))
		b.Asks.Title = fmt.Sprintf("%s the profile %s?", verb, name)
		return b
	}
	if r.Flag("active") {
		entry.Value = "In use"
	} else {
		entry.Buttons = []view.Button{press("Use", call("profiles.use"))}
		entry.Asides = append(entry.Asides, asks("Update", "profiles.update", "Replaces the settings in this profile with your current ones."))
	}
	entry.Asides = append(entry.Asides, asks("Remove", "profiles.remove", "The profile is deleted. Your settings stay as they are."))
	return entry
}

// holds is how many settings a profile has.
func holds(settings float64) string {
	if settings == 1 {
		return "1 setting"
	}
	return fmt.Sprintf("%.0f settings", settings)
}
