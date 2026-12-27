package pages

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAFrameIsWhatIsAroundThePages(t *testing.T) {
	m := machinetest.MadeUp()
	frame := Frame(m)
	if of := frame.Attention["sentinel"]; of.Count == 0 || of.Says == "" {
		t.Errorf("nothing needs attention: %v", frame.Attention)
	}
	if frame.Look.Colors["background"] == "" {
		t.Errorf("it has no colors: %v", frame.Look.Colors)
	}

	// Pages that there no longer are, or that can't be favorites, are left out.
	m = machinetest.Value(m, "atmos.favorites", "sound gone home disks")
	m = machinetest.Value(m, "atmos.list_orders", "software.packages 1, nonsense")
	frame = Frame(m)
	if !slices.Equal(frame.Favorites, []string{"sound", "disks"}) || frame.Kept.Orders["software.packages"] != 1 {
		t.Errorf("favorites %v, orders %v", frame.Favorites, frame.Kept.Orders)
	}
}

func TestAFrameSaysWhatIsNextToUndo(t *testing.T) {
	made := metric.Row{"id": "4", "at": 1.0, "name": "idle.lock", "was": "600", "now": "900", "undo": true, "next": "undo"}
	undone := metric.Row{"id": "5", "at": 2.0, "name": "sound.volume", "what": "Volume", "undone": true, "redo": true, "next": "redo"}
	frame := Frame(machinetest.Table(machinetest.MadeUp(), "atmos.changes", undone, made))
	if frame.Undo != "Lock the screen after" || frame.Redo != "Volume" {
		t.Errorf("undo %q, redo %q", frame.Undo, frame.Redo)
	}
	// What is on trial is answered first.
	trial := made.With("until", float64(1<<52))
	frame = Frame(machinetest.Table(machinetest.MadeUp(), "atmos.changes", trial))
	if len(frame.Trials) != 1 || frame.Undo != "" {
		t.Errorf("trials %v, undo %q", frame.Trials, frame.Undo)
	}
}

func TestTheServiceSaysWhetherItRecords(t *testing.T) {
	for _, on := range []bool{true, false} {
		record := Frame(machinetest.Value(machine.Machine{}, "history.collecting", on)).Service.Record
		if record == nil || record.On != on || record.Turns.Value != !on || record.Back.Value != on {
			t.Errorf("recording %v is %+v", on, record)
		}
	}
	service := Frame(machine.Machine{}).Service
	if service.Record != nil || service.Title == "" || service.Log.Does == nil {
		t.Errorf("before anything is read it is %+v", service)
	}
}
