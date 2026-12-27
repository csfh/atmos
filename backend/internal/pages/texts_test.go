package pages

import (
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/view"
)

// row is a label and what it says beside it, which is written alike with the rest.
func row(t *testing.T, label, hint, place string) {
	t.Helper()
	named(t, label, place)
	if hint == "" {
		return
	}
	told(t, hint, place)
	if strings.EqualFold(strings.TrimSuffix(hint, "."), label) {
		t.Errorf("%s: %q is said twice", place, label)
	}
}

// What holds for all texts of the window is held here: how each is written, and that a page says each thing once.
func TestTextsAreWrittenAlike(t *testing.T) {
	// The words that point at what is not named, which a section title must not be.
	vague := []string{"they", "them", "these", "it", "you", "yours", "here", "now", "everything"}
	for _, page := range All {
		named(t, page.Label, page.Slug)
		told(t, page.About, page.Slug)
		for _, section := range page.Sections {
			if section.Title == "" {
				continue
			}
			named(t, section.Title, page.Slug)
			for word := range strings.FieldsSeq(strings.ToLower(section.Title)) {
				if slices.Contains(vague, word) {
					t.Errorf("%s: %q says too little", page.Slug, section.Title)
				}
			}
		}
		for _, item := range itemsOf(page) {
			place := page.Slug + " " + item.key()
			switch item.kind {
			case view.Setting, view.Reading:
				row(t, item.label, item.hint, place)
			case view.Chart:
				named(t, item.label, place)
			case view.Note:
				told(t, item.label, place)
			case view.List:
				// Only the window's own shortcuts are never missing.
				if len(item.metrics) > 0 {
					named(t, item.list.None, place)
				}
				if item.list.Find != "" {
					named(t, "Search "+item.list.Find, place)
				}
			}
			for _, b := range item.buttons() {
				row(t, b.label, b.hint, place)
			}
		}
	}
}

// What tells how to use a section is read before its switches, which are the first things in it.
func TestHowToUseASectionIsToldFirst(t *testing.T) {
	for _, page := range All {
		for _, section := range page.Sections {
			for i, item := range section.Items {
				if i == 0 || item.kind != view.Note {
					continue
				}
				if strings.Contains(item.label, "The switch") || strings.Contains(item.label, "your password, except") {
					t.Errorf("%s: %q is read late in %q", page.Slug, item.label, section.Title)
				}
			}
		}
	}
}
