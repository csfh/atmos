package metric

import (
	"maps"
	"testing"
	"time"
)

// What a client goes by where there is nothing is what is read then.
func TestATextSaysWhereThereIsNone(t *testing.T) {
	for reads, want := range map[string]string{"": "Empty", "3 GB": "3 GB"} {
		read := func(*Host) (string, error) { return reads, nil }
		for _, d := range []Definition{
			Fact{Name: "a.bin", Read: read, Without: "Empty"}, Text{Name: "a.bin", Read: read, Without: "Empty"},
			Text{Name: "a.bin", Read: read, Without: "Empty", Folder: true},
		} {
			m := New(d)
			if s, err := m.Read.start()(NewHost(t.TempDir(), time.Now())); err != nil || !maps.Equal(s.values, Values{"": want}) || m.Without != "Empty" {
				t.Errorf("%q: %v %v", reads, s.values, err)
			}
		}
	}
}
