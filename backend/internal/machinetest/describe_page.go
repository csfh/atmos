package machinetest

import (
	"encoding/json"
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
)

// DescribePage is all that a page shows but for the rows of its lists, as text that says what changed when a test fails.
func DescribePage(page view.Page) string {
	var out strings.Builder
	for _, section := range page.Sections {
		fmt.Fprintf(&out, "# %s\n", section.Title)
		for _, item := range section.Items {
			out.WriteString(describeItem(item))
		}
	}
	return out.String()
}

func describeItem(item view.Item) string {
	var out strings.Builder
	say := func(name, what string) {
		if what != "" {
			fmt.Fprintf(&out, "  %s: %s\n", name, what)
		}
	}
	fmt.Fprintf(&out, "- %s %s\n", item.Kind, item.Key)
	say("label", item.Label)
	say("hint", item.Hint)
	say("is", flags(map[string]bool{
		"1reading": item.Reading, "2absent": item.Absent, "3whole": item.Whole, "4alert": item.Alert, "5waits": item.Waits,
	}))
	say("value", item.Value)
	say("copies", strings.TrimSpace(item.Copying+" "+item.Copies))
	if item.Remark != nil {
		say("remark", item.Remark.Says)
	}
	say("count", item.Count)
	say("for", strings.Join(item.For, " "))
	like := view.Entry{Switch: item.Switch, Slide: item.Slide, Buttons: item.Buttons, Leads: item.Leads}
	if item.Pick != nil {
		like.Picks = []view.Pick{*item.Pick}
	}
	writeControls(&out, say, like)
	if item.List != nil {
		say("list", asJSON(item.List))
		say("rows", fmt.Sprint(len(item.Rows)))
	}
	if item.Of != nil {
		say("drawing", item.Drawing+" "+asJSON(item.Of))
	}
	return out.String()
}

func asJSON(v any) string {
	text, err := json.Marshal(v)
	if err != nil {
		panic(err)
	}
	return string(text)
}
