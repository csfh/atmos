package view

// Result is one thing that a search found: a page, a setting, or something of this machine that has a name of its own.
// Each has what the window needs to draw it, and nothing about how it is drawn.
type Result struct {
	// Label is what it is called. A thing is called by its own name.
	Label string `json:"label"`
	// Kind is "page", "setting", "thing", "service" or "shortcut".
	Kind string `json:"kind"`
	// Group is the heading that it is listed under, with the others of its kind.
	Group string `json:"group"`
	// Page is the slug of the page it is on, and Section the title of the section it is in, if it has one.
	Page    string `json:"page"`
	Section string `json:"section,omitempty"`
	// At is where that is, in words: "Sound / Volume".
	At string `json:"at"`
	// Place is where it leads: the page, the setting or row on it, and what to search for there.
	Place Place `json:"place"`
	// Mark is what it is known by beside its name: an app by its icon, a theme by its slug, or else the page it is on
	// by none, which is the icon of the page.
	Mark *Mark `json:"mark,omitempty"`
	// Keys are those of a shortcut, in words: "Super + Q or Super + Shift + Q".
	Keys string `json:"keys,omitempty"`
	// Colors are those of a theme, so that its result is drawn in them as its card is.
	Colors *Colors `json:"colors,omitempty"`
	// All is one that leads to all that its list finds for the query, and not to one thing. Its label counts them.
	All bool `json:"all,omitempty"`
	// Why says why it was found, when its name doesn't say so. See Why.
	Why *Why `json:"why,omitempty"`
	// Missing is why this machine doesn't have it, in words. It is still shown, as its page says more.
	Missing string `json:"missing,omitempty"`
	// Buttons are what can be done with it now, as the window offers them.
	Buttons []Button `json:"buttons,omitempty"`
}

// Why is the words of what a result was found by. Whole sentences are sent, never cut: the window cuts them to fit its
// width, around the word that was asked for.
type Why struct {
	// Sentence is the sentence of the hint of a setting that has the word, or the whole description of a page.
	Sentence string `json:"sentence"`
	// Part is the part of a page's description that has the word, where the description is a list of several.
	Part string `json:"part,omitempty"`
	// Asked is the word of the query that the sentence has.
	Asked string `json:"asked,omitempty"`
}
