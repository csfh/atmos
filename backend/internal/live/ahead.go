package live

import (
	"context"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
)

// within is how long reading a page ahead may take at most.
const within = 10 * time.Second

// Ahead reads pages that are likely to be opened next, so that they have something to show then. What was read before is
// there already.
func Ahead(engine *metric.Engine, next []pages.Page) {
	var names []string
	for _, page := range next {
		for _, name := range page.Metrics() {
			if _, read := engine.Last(name); !read {
				names = append(names, name)
			}
		}
	}
	ctx, cancel := context.WithTimeout(context.Background(), within)
	defer cancel()
	// It is only about what is known after that.
	_, _ = engine.Get(ctx, names)
}
