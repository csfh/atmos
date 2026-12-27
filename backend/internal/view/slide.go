package view

// Slide is a slider.
type Slide struct {
	// Label is empty where there is nothing else to a row: then it stands beside its name.
	Label string `json:"label,omitempty"`
	// Name is what it is called where its row isn't seen, such as "Volume of Firefox".
	Name string `json:"name"`
	// Value is nil while it isn't known, or if it can't be, and None says so then.
	Value *float64 `json:"value"`
	None  string   `json:"none,omitempty"`
	Scale Scale    `json:"scale"`
	// Does is what moving it asks atmosd for, with where to as the argument Into, or as the value of a setting if that
	// is "value".
	Does Call   `json:"does"`
	Into string `json:"into"`
	// AsText is one whose value is sent as text.
	AsText bool `json:"as_text,omitempty"`
	// Mute is a switch for the sound that it sets.
	Mute *Switch `json:"mute,omitempty"`
	// Rests is one that has no effect as other things are now, though it can be set for later. Why says it to who can't
	// see that, where nothing beside it does.
	Rests bool   `json:"rests,omitempty"`
	Why   string `json:"why,omitempty"`
	// Asks is for typing its value.
	Asks *Dialog `json:"asks,omitempty"`
}
