package view

// Colors are those that a theme is known by, so that its card and its search result can show them. Any may be missing.
type Colors struct {
	Dark       bool   `json:"dark"`
	Background string `json:"background,omitempty"`
	Foreground string `json:"foreground,omitempty"`
	Accent     string `json:"accent,omitempty"`
}
