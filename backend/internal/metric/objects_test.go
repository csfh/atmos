package metric

import (
	"reflect"
	"testing"

	"github.com/godbus/dbus/v5"
)

// What the bus gives has to look like what the fixtures give, or only the tests work.
func TestPlainValue(t *testing.T) {
	for _, c := range []struct{ from, want any }{
		{[]string{"spare", "readonly"}, []any{"spare", "readonly"}},
		{[]string{}, []any{}},
		{uint16(311), 311.0},
		{dbus.ObjectPath("/a"), "/a"},
		{true, true},
	} {
		if got := plainValue(c.from); !reflect.DeepEqual(got, c.want) {
			t.Errorf("%#v became %#v", c.from, got)
		}
	}
}
