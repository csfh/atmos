package drawings

import "github.com/csfh/atmos/backend/internal/machine"

// InMemory is what the memory is used for.
type InMemory struct {
	// Used is how much of it is, from 0 to 1.
	Used  float64 `json:"used"`
	Parts []Part  `json:"parts"`
}

// Part is some of it.
type Part struct {
	// Kind is "used", "free" or "swap".
	Kind  string `json:"kind"`
	Label string `json:"label"`
	Value Said   `json:"value"`
}

// Memory is what the memory is used for.
func Memory(m machine.Machine) any {
	swap := read(m, "memory.swap_used")
	if total := known(m, "memory.swap_total"); total != "" {
		// No part of the bar shows how much of it that is.
		swap.Says += " of " + total
	}
	if swap.Reading || pending(m, "memory.swap_total") {
		swap = Said{Reading: true}
	}
	return InMemory{Used: share(m, "memory.usage"), Parts: []Part{
		{"used", "In use", read(m, "memory.used")},
		{"free", "Free", read(m, "memory.free")},
		{"swap", "Swap in use", swap},
	}}
}
