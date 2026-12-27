package pages

import (
	"maps"
	"slices"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// A button stands above its list, so that the rows of the list coming and going don't move it. Only what is not in the
// list is below it.
func TestAButtonStandsAboveItsList(t *testing.T) {
	below := []string{"network.wifi_join", "displays.identify"}
	for _, page := range All {
		for _, section := range page.Sections {
			inList := false
			for _, item := range section.Items {
				inList = inList || item.kind == view.List
				if inList && item.kind == view.Press && !slices.Contains(below, item.run.action) {
					t.Errorf("%s, %q: %s is below its list", page.Slug, section.Title, item.run.action)
				}
			}
		}
	}
}

// Fails when a button leaves out an argument, or gives one its action doesn't take.
func TestButtonsGiveWhatTheirActionsTake(t *testing.T) {
	for _, page := range All {
		for _, item := range itemsOf(page) {
			for _, b := range item.buttons() {
				place := page.Slug + " " + b.label
				if b.menu == nil {
					checkButton(t, b, place)
					continue
				}
				for _, value := range b.menu.values {
					each := *b
					each.args = view.Args{b.menu.argument: value}
					maps.Copy(each.args, b.args)
					each.menu = nil
					checkButton(t, &each, place+" "+b.menu.called(value))
					if each.call().Key != b.call().Key {
						t.Errorf("%s: its row won't tell how it went", place)
					}
				}
			}
		}
	}
}

// checkButton fails when a button leaves out an argument, or gives one its action doesn't take.
func checkButton(t *testing.T, b *button, place string) {
	t.Helper()
	named(t, b.label, place)
	for _, f := range b.fields {
		named(t, f.Label, place)
	}
	if b.question != "" {
		told(t, b.question, place)
	}
	call := b.call()
	var given []string
	for name := range call.Value.(view.Args) {
		given = append(given, name)
	}
	for _, f := range b.fields {
		given = append(given, f.Name)
	}
	if b.file != nil {
		given = append(given, b.file.Into)
	}
	// The window adds it once it has the file.
	if b.action == "omafile.use" {
		given = append(given, "check")
	}
	takes := metric.Actions()
	var action metric.Action
	for _, a := range takes {
		if a.Name == b.action {
			action = a
		}
	}
	for _, column := range action.Takes {
		if !column.MayBeMissing && !slices.Contains(given, column.Name) {
			t.Errorf("%s: %s needs %s", place, b.action, column.Name)
		}
		if value, ok := call.Value.(view.Args)[column.Name]; ok && !holdsAs(column.Holds(), value) {
			t.Errorf("%s: %s is not %s", place, column.Name, column.Holds())
		}
	}
	for _, name := range given {
		if !slices.ContainsFunc(action.Takes, func(c metric.Column) bool { return c.Name == name }) {
			t.Errorf("%s: takes no %s", place, name)
		}
	}
}

// holdsAs is whether a value is of the kind that an argument holds.
func holdsAs(kind string, value any) bool {
	switch kind {
	case "text":
		_, ok := value.(string)
		return ok
	case "flag":
		_, ok := value.(bool)
		return ok
	case "number":
		_, ok := value.(float64)
		return ok
	}
	return true
}

// written is what holds for every text: one kind of quotes, one word for one thing.
func written(t *testing.T, text, place string) {
	t.Helper()
	first, _ := utf8.DecodeRuneInString(strings.TrimLeft(text, "`"))
	if !unicode.IsUpper(first) && !unicode.IsDigit(first) {
		t.Errorf("%s: %q starts small", place, text)
	}
	if strings.Contains(text, `"`) {
		t.Errorf("%s: %q has straight quotes", place, text)
	}
	if strings.Count(text, "`")%2 != 0 {
		t.Errorf("%s: %q leaves code open", place, text)
	}
	if strings.Contains(strings.ToLower(text), "computer") {
		t.Errorf("%s: %q should say machine", place, text)
	}
}

// named is a label, a title, a button, or an empty state.
func named(t *testing.T, text, place string) {
	t.Helper()
	written(t, text, place)
	if strings.HasSuffix(text, ".") || strings.HasSuffix(text, ":") || strings.HasSuffix(text, "!") {
		t.Errorf("%s: %q is a name, not a sentence", place, text)
	}
}

// told is a hint, a note, or a question's text.
func told(t *testing.T, text, place string) {
	t.Helper()
	written(t, text, place)
	if !strings.HasSuffix(text, ".") {
		t.Errorf("%s: %q has no full stop", place, text)
	}
}
