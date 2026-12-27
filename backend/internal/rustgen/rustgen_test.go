package rustgen

import (
	"os"
	"testing"
)

func TestTheRustSideIsUpToDate(t *testing.T) {
	for _, file := range Files {
		got, err := os.ReadFile("../../" + file.Path)
		if err != nil {
			t.Fatal(err)
		}
		if string(got) != file.Source() {
			t.Errorf("%s is out of date: run `just build`", file.Path)
		}
	}
}
