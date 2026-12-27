package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// What was changed, or couldn't be, leads to where it is set, not to a preview that is made of it. Each setting that can
// be changed is at home on its own page.
func TestASettingIsAtHomeWhereItIsSet(t *testing.T) {
	for _, page := range All {
		for _, item := range itemsOf(page) {
			if item.kind != "setting" {
				continue
			}
			of, ok := metric.Named(item.metric())
			if !ok || of.Write == nil {
				continue
			}
			place, _, found := home(item.metric())
			if !found || place.Page != page.Slug || place.Key != item.key() {
				t.Errorf("%s is at home at %+v, not on %s", item.metric(), place, page.Slug)
			}
		}
	}
}
