package metric

import (
	"errors"
	"path/filepath"
	"reflect"
	"testing"
	"time"
)

func TestUnderATestRootNothingRuns(t *testing.T) {
	root := t.TempDir()
	effect := filepath.Join(root, "effects", "admin turn it on", "etc", "it")
	if err := Replace(effect, []byte("on"), 0o644); err != nil {
		t.Fatal(err)
	}
	h := NewHost(root, time.Now())
	if err := errors.Join(h.Run("rm", "-rf", "x"), h.Admin("turn", "it", "on")); err != nil {
		t.Fatal(err)
	}
	if got := h.Did(); !reflect.DeepEqual(got, []string{"rm -rf x", "admin turn it on"}) {
		t.Errorf("did %q", got)
	}
	if text, err := h.Text("/etc/it"); text != "on" || err != nil {
		t.Errorf("%q %v", text, err)
	}
}
