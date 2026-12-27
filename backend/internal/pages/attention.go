package pages

import (
	"fmt"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// watched is what is looked after.
const watched = "Disks, drives, services, and Hyprland's configuration"

// troubles are the problems that somebody ignores, or that nobody does. What can't be read on the open page is told
// there, and is no problem any more once another page is open.
func troubles(m machine.Machine, ignored bool) []metric.Row {
	return slices.DeleteFunc(slices.Clone(m.Rows("diagnostics.problems")), func(r metric.Row) bool {
		return r.Flag("unread") || r.Flag("ignored") != ignored
	})
}

// Attention is how many things on a page need some, for the sidebar to count.
func Attention(m machine.Machine, page string) int {
	if page != sentinelPage.Slug {
		return 0
	}
	return len(troubles(m, false))
}

// NeedAttention is that so many things do, in words.
func NeedAttention(count int) string {
	if count == 1 {
		return "1 thing needs attention"
	}
	return fmt.Sprint(count, " things need attention")
}

// Wellness is how the machine is, for a page that sums it up.
type Wellness struct {
	// Wrong is whether something needs attention, or nil while that isn't known.
	Wrong *bool  `json:"wrong"`
	Says  string `json:"says"`
	More  string `json:"more"`
}

func health(m machine.Machine) Wellness {
	now := m.Reading("diagnostics.problems")
	switch {
	case now.State == metric.Pending:
		return Wellness{Says: "Checking for problems", More: watched}
	case !m.Read(now.Name):
		return Wellness{Says: "Couldn't check for problems", More: words.Sentence(words.Why(now))}
	}
	all, ignored := troubles(m, false), len(troubles(m, true))
	wrong := len(all) > 0
	well := Wellness{Wrong: &wrong, Says: "Nothing needs attention", More: watched}
	switch {
	case wrong:
		well.Says, well.More = NeedAttention(len(all)), summedUp(all)
	case ignored > 0:
		well.More = fmt.Sprint(ignored, " ignored")
	}
	return well
}

// summedUp is what is wrong, in one line: one problem with its reason, or the names of several by the page that has
// them.
func summedUp(all []metric.Row) string {
	if len(all) == 1 {
		return all[0].Text("title") + ": " + wrong(all[0]).String()
	}
	type named struct {
		page  string
		names []string
	}
	var pages []*named
	for _, r := range all {
		// Hyprland has no page. Which files and lines they are would be long.
		page, name := "", "Hyprland's configuration"
		if place, _, ok := home(r.Text("table")); ok {
			page, name = Label(place.Page), r.Text("title")
		}
		at := slices.IndexFunc(pages, func(had *named) bool { return had.page == page })
		if at < 0 {
			at, pages = len(pages), append(pages, &named{page: page})
		}
		if !slices.Contains(pages[at].names, name) {
			pages[at].names = append(pages[at].names, name)
		}
	}
	var told []string
	for _, page := range pages {
		said := words.Few(page.names)
		if page.page != "" {
			said = page.page + ": " + said
		}
		told = append(told, said)
	}
	return strings.Join(told, " · ")
}
