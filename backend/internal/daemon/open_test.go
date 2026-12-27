package daemon

import (
	"os"
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics" // what pages are made of
)

// madeUp is a daemon for a copy of the made-up machine, which can be changed.
func madeUp(t *testing.T) *client {
	t.Helper()
	root := t.TempDir()
	if err := os.CopyFS(root, os.DirFS("../metrics/testdata/before")); err != nil {
		t.Fatal(err)
	}
	socket, _, _ := start(t, &Daemon{Metrics: metric.All(), Root: root}, 0)
	return dial(t, socket)
}

// until reads on until an event of this name has what is looked for. It fails if an answer comes before it.
func (c *client) until(t *testing.T, name string, has func(result map[string]any) bool) {
	t.Helper()
	for range 1000 {
		m := c.next(t)
		if m["event"] == nil {
			t.Fatalf("it was answered before the %s said so: %v", name, m)
		}
		if result, ok := m["result"].(map[string]any); ok && m["event"] == name && has(result) {
			return
		}
	}
	t.Fatalf("no %s ever said so", name)
}

func item(update map[string]any, key string) map[string]any {
	items, _ := update["items"].([]any)
	for _, one := range items {
		if one := one.(map[string]any); one["key"] == key {
			return one
		}
	}
	return nil
}

// Whoever has a page open gets all of it, and then hears of a change on it before the change is answered.
func TestAnOpenPageShowsAChangeBeforeItIsDone(t *testing.T) {
	c := madeUp(t)
	c.ask(t, `{"op":"pages.open","key":"accessibility"}`)
	c.until(t, "page", func(all map[string]any) bool {
		return all["sections"] != nil && item(all, "accessibility.reduce_motion") != nil
	})
	c.ask(t, `{"id":3,"op":"frame.open"}`)
	for m := c.next(t); m["id"] != 3.0; m = c.next(t) {
	}
	c.ask(t, `{"op":"metrics.set","key":"atmos.compact_sidebar","value":true}`)
	c.until(t, "frame", func(frame map[string]any) bool { return frame["kept"].(map[string]any)["compact"] == true })
}

func TestAPageIsShownOnceToWhoeverAsks(t *testing.T) {
	c := madeUp(t)
	page, _ := c.reply(t, `{"op":"pages.get","key":"windows"}`)["result"].(map[string]any)
	if page["slug"] != "windows" || len(page["sections"].([]any)) < 3 {
		t.Errorf("the page is %v", page)
	}
	groups := c.reply(t, `{"op":"pages.list"}`)["result"].(map[string]any)["groups"].([]any)
	if len(groups) != 6 {
		t.Errorf("there are %d groups of pages", len(groups))
	}
	for _, op := range []string{"pages.open", "pages.get"} {
		if got := c.reply(t, `{"op":"`+op+`","key":"no-such"}`); got["ok"] != false {
			t.Errorf("%s of a page that there isn't gave %v", op, got)
		}
	}
}

// What an action has changed is read again, and that is told before the action is over.
func TestAnOpenPageShowsWhatAnActionDidBeforeItIsDone(t *testing.T) {
	c := madeUp(t)
	c.reply(t, `{"id":2,"op":"pages.open","key":"environment"}`)
	c.ask(t, `{"op":"actions.run","key":"environment.set","value":{"name":"PAGER","value":"less"}}`)
	c.until(t, "page", func(page map[string]any) bool {
		rows, _ := item(page, "list environment.variables")["rows"].([]any)
		return slices.ContainsFunc(rows, func(row any) bool { return row.(map[string]any)["key"] == "PAGER" })
	})
}

// The charts of a page come by themselves, and all again when another time is chosen.
func TestAnOpenPageHasItsCharts(t *testing.T) {
	c := madeUp(t)
	charts := func(ago string) {
		for m := c.next(t); ; m = c.next(t) {
			all, _ := m["result"].([]any)
			if m["event"] == "charts" && len(all) == 12 && all[0].(map[string]any)["ago"] == ago {
				return
			}
		}
	}
	c.ask(t, `{"id":2,"op":"pages.open","key":"monitor"}`)
	charts("24 hours ago")
	c.ask(t, `{"op":"metrics.set","key":"atmos.chart_span","value":"hour"}`)
	charts("An hour ago")
}

// openPage opens a page and waits until a list of it is read.
func (c *client) openPage(t *testing.T, page, list string) {
	t.Helper()
	c.ask(t, `{"op":"pages.open","key":"`+page+`"}`)
	for is := map[string]any(nil); is == nil || is["reading"] != nil; {
		is = item(c.event(t, "page"), list)
	}
}
