package view

// Field is something to type before a button does what it is for.
type Field struct {
	// Name is the argument that it fills, or "value" for that of a setting.
	Name string `json:"name"`
	// Label is empty when the title of its dialog says as much.
	Label string `json:"label,omitempty"`
	// Now is what is there before anything is typed.
	Now string `json:"now,omitempty"`
	// Suggested is that Now is only an idea, as a name for a new file. Accepting it as it is does something.
	Suggested bool `json:"suggested,omitempty"`
	// Example shows while it is empty, where its label doesn't say enough.
	Example string `json:"example,omitempty"`
	Secret  bool   `json:"secret,omitempty"`
	// Optional is one that may be left empty, and is then left out.
	Optional bool `json:"optional,omitempty"`
	// Long is one that can be long, and is read letter by letter.
	Long bool `json:"long,omitempty"`
	// Named is one that is a secret if the name typed beside it says so.
	Named bool `json:"named,omitempty"`
}
