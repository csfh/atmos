package view

import "reflect"

// Update is what is new about a page. The first is all of it.
type Update struct {
	Page string `json:"page"`
	// Sections are what stands where. They are left out when that is as before.
	Sections []Outline `json:"sections,omitempty"`
	// Items are those that are new or not as they were.
	Items []Item `json:"items,omitempty"`
}

// Outline is a section with the keys of its items.
type Outline struct {
	Title string   `json:"title"`
	Keys  []string `json:"keys"`
}

// Since is what is new about a page since another moment, and whether anything is.
func (p Page) Since(had Page) (Update, bool) {
	out := Update{Page: p.Slug}
	if outline := p.outline(); !reflect.DeepEqual(outline, had.outline()) {
		out.Sections = outline
	}
	before := map[string]Item{}
	for _, section := range had.Sections {
		for _, item := range section.Items {
			before[item.Key] = item
		}
	}
	for _, section := range p.Sections {
		for _, item := range section.Items {
			if was, ok := before[item.Key]; !ok || !reflect.DeepEqual(was, item) {
				out.Items = append(out.Items, item)
			}
		}
	}
	return out, out.Sections != nil || out.Items != nil
}

func (p Page) outline() []Outline {
	var out []Outline
	for _, section := range p.Sections {
		keys := make([]string, len(section.Items))
		for i, item := range section.Items {
			keys[i] = item.Key
		}
		out = append(out, Outline{section.Title, keys})
	}
	return out
}
