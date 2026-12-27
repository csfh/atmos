package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// What atmosd offers but no page has would be work for nobody.
func TestEverythingAtmosdOffersIsOnAPage(t *testing.T) {
	// What the frame around every page is made from counts as shown there, as the window's own settings do.
	shown := map[string]bool{}
	for _, name := range Around {
		shown[name] = true
	}
	for _, page := range All {
		for _, name := range page.Metrics() {
			shown[name] = true
		}
	}
	var missing []string
	for _, m := range metric.All() {
		if !shown[m.Name] {
			missing = append(missing, m.Name)
		}
	}
	if len(missing) > 0 {
		t.Errorf("on no page: %v", missing)
	}
}
