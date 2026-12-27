package live

import (
	"reflect"

	"github.com/csfh/atmos/backend/internal/search"
)

// Seek searches a list of the page, and again whenever its rows are others, until the query is empty.
func (p *Page) Seek(list, query string) {
	p.telling.Lock()
	defer p.telling.Unlock()
	if query == "" {
		delete(p.sought, list)
		return
	}
	p.seek(list, query)
}

// seek tells what is found now if that isn't known. It is called with what was sent locked.
func (p *Page) seek(list, query string) {
	now := search.InList(p.sent, list, query)
	if !reflect.DeepEqual(now, p.sought[list]) {
		p.sought[list] = now
		p.to.Sought(now)
	}
}
