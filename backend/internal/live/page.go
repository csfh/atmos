// Package live keeps what a client shows up to date.
package live

import (
	"sync"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Page is a page that somebody has open.
type Page struct {
	*feed
	page pages.Page
	send func(view.Update)

	telling sync.Mutex // for what was sent, so that one update is after the other
	sent    view.Page
}

// Open sends all of a page, and then what is new about it until it is closed. Paths on it are written from this home.
func Open(engine *metric.Engine, page pages.Page, home string, send func(view.Update)) (*Page, error) {
	p := &Page{page: page, send: send}
	// Nothing is told before the feed is there.
	p.telling.Lock()
	feed, err := follow(engine, page.Metrics(), home, p.Tell)
	p.feed = feed
	p.telling.Unlock()
	if err != nil {
		return nil, err
	}
	p.Tell()
	return p, nil
}

// Close ends it. What is being sent may still arrive.
func (p *Page) Close() { p.stop() }

// Tell sends what is new at once. Whoever has changed a setting is to see the page say so before hearing that it is done.
func (p *Page) Tell() {
	p.telling.Lock()
	defer p.telling.Unlock()
	now := p.page.Show(p.machine())
	if update, any := now.Since(p.sent); any {
		p.sent = now
		p.send(update)
	}
}
