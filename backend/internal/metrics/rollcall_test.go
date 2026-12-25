package metrics

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestRollcall(t *testing.T) {
	root := t.TempDir()
	put := func(file, text string) {
		file = filepath.Join(root, file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := rollcall(metric.NewHost(root, time.Now())); err == nil || !strings.Contains(err.Error(), "this version") {
		t.Errorf("without the command: %v", err)
	}
	put("usr/bin/omarchy-rollcall", "")
	command := "commands/omarchy-rollcall --json " + strings.Join(parts, " ")
	put(command, `{"checks": [
		{"id": "wifi", "result": "fail", "detail": "Wi-Fi card 14c3:0717 (no driver) has no wireless interface"},
		{"id": "bluetooth", "result": "skip", "detail": "turned off"},
		{"id": "touchpad", "result": "skip", "detail": "not a laptop"},
		{"id": "battery", "result": "skip", "detail": "no battery"},
		{"id": "graphics", "result": "pass", "detail": "AMD Radeon (radeonsi, navi21)"}]}`)
	rows, err := rollcall(metric.NewHost(root, time.Now()))
	var got []string
	for _, r := range rows {
		got = append(got, fmt.Sprint(r["part"], " ", r["result"], " ", r["about"]))
	}
	want := "wifi fail Wi-Fi card 14c3:0717 (no driver) has no wireless interface, bluetooth skip turned off, graphics pass AMD Radeon"
	if strings.Join(got, ", ") != want || err != nil {
		t.Errorf("%q, %v", got, err)
	}
	put(command, "")
	if _, err := rollcall(metric.NewHost(root, time.Now())); err == nil {
		t.Error("nothing was said, and it is taken for an answer")
	}
}
