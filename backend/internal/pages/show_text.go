package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// mayBeEmpty are the texts that can be left empty, which their hint then says the meaning of.
var mayBeEmpty = []string{"bar.weather_location", "film.audio_languages", "film.subtitle_languages"}

// showText is what is typed or chosen in a dialog.
func (i Item) showText(m machine.Machine, of metric.Metric, value string, out *view.Item) {
	out.Value = words.Value(of, value, m.Home)
	does := view.Set(of.Name, nil)
	change := view.Button{Label: "Change", Does: &does}
	if of.Folder {
		out.Copies, out.Copying = value, "Copy path"
		change.File = &view.File{Kind: "folder", Title: i.label, From: value, Into: "value"}
		if open := opens(of.Name); open != nil && words.Remark(m.Reading(of.Name)) == "" {
			// Beside two buttons it would have no room.
			out.Buttons, out.Whole = append(out.Buttons, *open), true
		}
	} else {
		out.Copies, out.Copying = out.Value, "Copy value"
		field := view.Field{Name: "value", Now: value, Optional: slices.Contains(mayBeEmpty, of.Name)}
		change.Asks = &view.Dialog{
			Title: "Change " + words.Within(i.label), Body: i.hint, Fields: []view.Field{field}, Button: change.Label,
		}
	}
	out.Buttons = append(out.Buttons, change)
}

// opens is the button that opens the folder that a setting names.
func opens(setting string) *view.Button {
	recordings := setting == "capture.recording_folder"
	if !recordings && setting != "capture.screenshot_folder" {
		return nil
	}
	which := map[bool]string{true: "true", false: "false"}[recordings]
	does := view.Run("capture.open_folder", view.Args{"recordings": recordings}, which)
	return &view.Button{Label: "Open", Does: &does}
}
