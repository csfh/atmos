package metrics

import (
	"fmt"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "capture.screenshot", Takes: []Column{TextColumn("area")}, Run: func(h *Host, a Args) (string, error) {
		if !slices.Contains([]string{"smart", "region", "windows", "fullscreen"}, a.Text("area")) {
			return "", fmt.Errorf("there is no %q", a.Text("area"))
		}
		return "", h.LaunchWith(captureFolders(h), "omarchy-capture-screenshot", a.Text("area"))
	}})
}
