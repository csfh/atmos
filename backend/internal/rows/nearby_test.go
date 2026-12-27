package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// A device nearby says what it is once.
func TestANearbyDeviceSaysWhatItIsOnce(t *testing.T) {
	m := machinetest.Table(machinetest.MadeUp(), "bluetooth.nearby",
		metric.Row{"address": "1", "name": "JBL 3", "kind": "Speaker"},
		metric.Row{"address": "2", "name": "Somebody's Phone", "kind": "Phone"},
		metric.Row{"address": "3", "name": "Thing", "kind": ""},
	)
	all := Nearby(m)
	var details []string
	for _, e := range all {
		details = append(details, e.Detail.String())
	}
	if want := []string{"Speaker", "", ""}; !sameStrings(details, want) {
		t.Errorf("details %q, want %q", details, want)
	}
	if want := view.Device("Phone"); all[1].Mark == nil || *all[1].Mark != *want {
		t.Errorf("mark %v, want %v", all[1].Mark, want)
	}
}

func sameStrings(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}
