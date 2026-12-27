package search

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

func TestASearchLeadsToTheSettingOfARow(t *testing.T) {
	at := func(m machine.Machine, key string) view.Place {
		return leadsTo(m, found{page: "displays", key: key, hasKey: true}, "")
	}
	screen := func(name string) metric.Row { return metric.Row{"name": name, "on": true} }
	one := machinetest.Table(machinetest.MadeUp(), "displays.connected", screen("DP-1"))
	two := machinetest.Table(machinetest.MadeUp(), "displays.connected", screen("DP-1"), screen("DP-2"))

	scale := view.Place{Page: "displays", Key: "list displays.connected", Setting: "Scale"}
	if got := at(one, "list displays.connected Scale"); got != scale {
		t.Errorf("scale is at %+v", got)
	}
	if got, want := at(one, "displays.brightness"), (view.Place{Page: "displays", Key: "displays.brightness"}); got != want {
		t.Errorf("the brightness of one display is at %+v", got)
	}
	if got, want := at(two, "displays.brightness"), (view.Place{Page: "displays", Key: "list displays.connected", Setting: "Brightness"}); got != want {
		t.Errorf("the brightness of each of two displays is at %+v", got)
	}
}
