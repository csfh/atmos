// Package live keeps what a client shows up to date.
package live

import (
	"sync"

	"github.com/csfh/atmos/backend/internal/charts"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Page is a page that somebody has open.
type Page struct {
	*feed
	page pages.Page
	to   To

	telling sync.Mutex // for what was sent, so that one update is after the other
	sent    view.Page
	// sought is what is searched for in its lists, by their keys, with what was found last.
	sought map[string]view.Sought
	recent []*recent
	// charts is nil for a page that has none.
	charts *history
}

// To is where what is new goes.
type To struct {
	Page   func(view.Update)
	Charts func([]view.Plot)
	Sought func(view.Sought)
}

// Open sends all of a page, and then what is new about it until it is closed. Paths on it are written from this home.
func Open(engine *metric.Engine, store *metric.Store, page pages.Page, home string, to To) (*Page, error) {
	p := &Page{page: page, to: to, sought: map[string]view.Sought{}}
	for _, name := range page.Recent() {
		p.recent = append(p.recent, &recent{name: name, store: store})
	}
	if names := page.Charts(); names != nil {
		p.charts = &history{store: store, names: names, send: to.Charts, turned: make(chan charts.Span, 1)}
	}
	// Nothing is told before the feed is there.
	p.telling.Lock()
	feed, err := follow(engine, page.Metrics(), home, p.Tell)
	p.feed = feed
	p.telling.Unlock()
	if err != nil {
		return nil, err
	}
	p.Tell()
	if p.charts != nil {
		go p.charts.run(p.open, p.machine)
	}
	return p, nil
}

// Close ends it. What is being sent may still arrive.
func (p *Page) Close() { p.stop() }

// Shown is the page as it was sent last.
func (p *Page) Shown() view.Page {
	p.telling.Lock()
	defer p.telling.Unlock()
	return p.sent
}

// Tell sends what is new at once. Whoever has changed a setting is to see the page say so before hearing that it is done.
func (p *Page) Tell() {
	p.telling.Lock()
	defer p.telling.Unlock()
	m := p.machine()
	m.Recent = map[string][]machine.Sample{}
	for _, r := range p.recent {
		m.Recent[r.name] = r.with(m.Reading(r.name))
	}
	if p.charts != nil {
		p.charts.of(m)
	}
	now := p.page.Show(m)
	if update, any := now.Since(p.sent); any {
		p.sent = now
		p.to.Page(update)
		for list, had := range p.sought {
			p.seek(list, had.Query)
		}
	}
}
