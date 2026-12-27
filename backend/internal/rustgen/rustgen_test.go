package rustgen

import (
	"os"
	"testing"
)

func TestTheRustSideIsUpToDate(t *testing.T) {
	got, err := os.ReadFile("../../" + Path)
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != Source() {
		t.Error("crates/metrics/src/generated.rs is out of date: run `just build`")
	}
}
