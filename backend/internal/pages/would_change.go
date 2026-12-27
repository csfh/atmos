package pages

import (
	"cmp"
	"fmt"
	"slices"

	"github.com/csfh/atmos/backend/internal/words"
)

// wouldChange is what a profile would change: one setting by its name, and more by the pages that they are on.
func wouldChange(settings []string) string {
	if len(settings) == 1 {
		name := NameOf(settings[0])
		if name.Page == "" {
			return "Changes " + name.Name
		}
		return "Changes " + name.Name + " in " + Label(name.Page)
	}
	var pages []string
	for _, setting := range settings {
		name := NameOf(setting)
		pages = append(pages, cmp.Or(Label(name.Page), name.Name))
	}
	return fmt.Sprintf("Changes %d settings in %s", len(settings), words.Few(slices.Compact(pages)))
}
