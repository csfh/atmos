package pages

import (
	"fmt"
	"path/filepath"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// load asks whether to use a settings file that would change these.
func load(args metric.Args, would []string) *view.Button {
	file := args.Text("file")
	does := view.Run("omafile.use", view.Args{"file": file, "check": false})
	return &view.Button{Label: "Load", Does: &does, Asks: &view.Dialog{
		Title: fmt.Sprintf("Load the settings from %s?", filepath.Base(file)),
		Body:  fileWouldChange(would) + " You can undo all of it with Ctrl + Z.", Button: "Load",
	}}
}

// fileWouldChange is what a settings file would change, before it does.
func fileWouldChange(settings []string) string {
	switch count := len(settings); {
	case count == 1:
		return "This changes 1 setting: " + which(settings) + "."
	case count <= few:
		return fmt.Sprintf("This changes %d settings: %s.", count, which(settings))
	}
	return "This changes " + which(settings) + "."
}
