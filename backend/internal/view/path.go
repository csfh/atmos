package view

import "strings"

// ByPath is a dialog to type the path in, for a desktop that has none of its own to choose a file with.
func (f File) ByPath() Dialog {
	what, path, button := "the path of a folder, for example `~/Pictures`", f.From, "Change"
	switch f.Kind {
	case "open":
		what, button = "the path of the file", "Use file"
		if len(f.Endings) > 0 {
			what = "the path of a " + anyOf(f.Endings) + " file, for example `~/example." + f.Endings[0] + "`"
		}
	case "save":
		what, path, button = "where to save the file", "~/"+f.Name, "Save"
	}
	field := Field{Name: f.Into, Now: path, Suggested: f.Kind == "save"}
	if f.Kind != "folder" {
		field.Label = "Path"
	}
	return Dialog{
		Title: f.Title, Body: "The desktop's file picker didn't open. Enter " + what + ".", Button: button,
		Fields: []Field{field},
	}
}

// anyOf are endings in a sentence: ".png, .jpg, or .webp".
func anyOf(endings []string) string {
	last := len(endings) - 1
	switch last {
	case 0:
		return "." + endings[0]
	case 1:
		return "." + endings[0] + " or ." + endings[1]
	}
	return "." + strings.Join(endings[:last], ", .") + ", or ." + endings[last]
}
