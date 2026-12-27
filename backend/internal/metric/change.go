package metric

import "time"

// changes is the part of the engine that changes the machine, and remembers how it was.
type changes struct {
	// settleFor and trialFor replace settleWithin and TrialTime in tests.
	settleFor, trialFor time.Duration

	busy    keyed
	journal journal
}

// Done is what came of a change.
type Done struct {
	// Said is for the user, or "" when it speaks for itself.
	Said string `json:"said,omitempty"`
	// Missed is what couldn't be changed, where other settings were.
	Missed misses `json:"missed,omitempty"`
	// Would is which settings an action would change, that was only asked about that.
	Would []string `json:"would,omitempty"`
	// Change is its row in the list of changes. There is none when nothing is another way than before.
	Change Row `json:"change,omitempty"`
}
