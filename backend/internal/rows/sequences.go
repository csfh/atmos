package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Sequences are what the Compose key types. Those in the file of whoever sits here can be changed, and come first.
func Sequences(m machine.Machine) []view.Entry {
	all := m.Rows("input.compose")
	own := 0
	for own < len(all) && all[own].Flag("own") {
		own++
	}
	var out []view.Entry
	for _, r := range all {
		out = append(out, sequence(r))
	}
	if own > 0 && own < len(out) {
		head(out, []group{{0, "added", "Added sequences"}, {own, "other", "Other sequences"}})
	}
	return out
}

func sequence(r metric.Row) view.Entry {
	keys, text := r.Text("keys"), r.Text("text")
	e := view.Entry{
		Key: keys, Title: text, Detail: view.Details(symbolName(text)),
		Keys: []string{strings.ReplaceAll(keys, " ", " + ")},
	}
	if !r.Flag("own") {
		return e
	}
	change := asked("Change", "", view.Run("input.change_compose", view.Args{"was": keys, "keys": keys, "text": text}, keys),
		view.Field{Name: "keys", Label: "Keys"}, view.Field{Name: "text", Label: "Text"})
	change.Asks.Of = "the sequence for"
	remove := confirmed("Remove", "The keys then no longer type this.",
		view.Run("input.remove_compose", view.Args{"keys": keys}, keys), "the sequence for")
	e.Buttons = []view.Button{change}
	e.Asides = []view.Button{remove}
	return e
}

// symbolNames are the symbols that Omarchy has a sequence for, by what they are called, for whoever can't see them.
// Nothing is named for other texts, which say it themselves.
var symbolNames = map[string]string{
	"😄": "Grinning face with smiling eyes", "😂": "Face with tears of joy", "😍": "Smiling face with heart eyes",
	"✌": "Victory hand", "❤": "Red heart", "👍": "Thumbs up", "👎": "Thumbs down", "🖕": "Middle finger",
	"🤞": "Crossed fingers", "🤘": "Sign of the horns", "😘": "Face blowing a kiss", "🙄": "Face with rolling eyes",
	"🤤": "Drooling face", "💰": "Money bag", "🎉": "Party popper", "💯": "Hundred points", "🥂": "Clinking glasses",
	"🙏": "Folded hands", "😉": "Winking face", "👌": "OK hand", "👋": "Waving hand", "💪": "Flexed biceps",
	"🤯": "Exploding head", "—": "Em dash",
}

// symbolName is what a symbol is called. Some ask to be drawn in color, and some leave that open, so the variation
// selector at the end is not counted.
func symbolName(text string) string {
	return symbolNames[strings.TrimRight(text, "\uFE0F")]
}
