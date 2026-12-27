package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Under its name nothing says that name once more, and the value of a variable is no description.
func TestANameIsNotSaidTwice(t *testing.T) {
	m := machinetest.MadeUp()
	app := func(name, about string) metric.Row {
		return metric.Row{"id": name, "name": name, "comment": about, "source": "", "at_login": false, "icon": "", "command": ""}
	}
	m = machinetest.Table(m, "apps.installed", app("Firefox", "Browse the web"), app("Zed", "zed "), app("Kitty", ""), app("Zoom", "Zoom calls"))
	var got []string
	for _, e := range Apps(m) {
		got = append(got, e.Detail.String())
	}
	want := []string{"Browse the web", "", "", "Zoom calls"}
	for i := range want {
		if i >= len(got) || got[i] != want[i] {
			t.Fatalf("got %q, want %q", got, want)
		}
	}
	m = machinetest.Table(machinetest.MadeUp(), "environment.variables", metric.Row{"name": "EDITOR", "value": "editor", "mine": true, "secret": false})
	if got := Variables(m)[0].Detail.String(); got != "editor" {
		t.Errorf("variable detail %q", got)
	}
}
