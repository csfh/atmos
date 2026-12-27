package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Vital is one of the most important readings.
type Vital struct {
	// Label is empty as long as it isn't known which reading it will be.
	Label string `json:"label"`
	Value Said   `json:"value"`
	// Captions say more about it. They say the same, each in fewer words than the one before: the first that fits is
	// shown. There are none before it is read.
	Captions []string    `json:"captions,omitempty"`
	Meter    *view.Meter `json:"meter,omitempty"`
	// Recent are the last minutes of it, as a line.
	Recent *Recent `json:"recent,omitempty"`
	// Leads is where there is more about it.
	Leads *view.Place `json:"leads,omitempty"`
}

// captions are what to say of a reading, unless there is something to say about how it was read.
func captions(m machine.Machine, name string, says ...string) []string {
	if pending(m, name) {
		return nil
	}
	if remark := words.Remark(m.Reading(name)); remark != "" {
		return []string{remark}
	}
	return says
}
