package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Wallpapers are those of the theme.
func Wallpapers(m machine.Machine) any {
	const setting, table = "appearance.wallpaper", "appearance.wallpapers"
	out := Gallery{
		Setting: setting, Label: "Wallpaper",
		Below: "Includes wallpapers from the theme and your own, which are in `~/.config/omarchy/backgrounds`.",
	}
	now, known := m.Text(setting)
	if !known && !pending(m, setting) { // its file may be gone. Another can be picked
		out.Above = words.Sentence(words.Remark(m.Reading(setting)))
	}
	switch {
	case pending(m, setting, table):
		out.Reading = true
		return out
	case len(m.Rows(table)) == 0:
		out.None, out.Above, out.Below = none(m, "No wallpapers", table, setting), "", ""
		return out
	}
	for _, picture := range m.Rows(table) {
		file, name := picture.Text("file"), picture.Text("name")
		choice := Choice{
			Key: "wallpaper-" + file, Name: name, Value: file, On: file == now, Picture: picture.Text("preview"),
		}
		if picture.Flag("own") {
			after := "The file is moved to the trash."
			if choice.On {
				after = "The file is moved to the trash, and another wallpaper is shown."
			}
			does := view.Run("appearance.remove_wallpaper", view.Args{"file": file}, file)
			choice.Removes = removes("wallpaper", name, after, does)
		}
		out.Choices = append(out.Choices, choice)
	}
	return out
}
