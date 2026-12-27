package drawings

import (
	"cmp"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// unknown stands for what can't be read.
const unknown = "—"

func pending(m machine.Machine, names ...string) bool {
	for _, name := range names {
		if m.State(name) == metric.Pending {
			return true
		}
	}
	return false
}

// known is a metric in words, or empty while there is none.
func known(m machine.Machine, name string) string {
	of, _ := metric.Named(name)
	value := m.Value(name)
	if value == nil {
		return ""
	}
	return words.Value(of, value, m.Home)
}

// shown is a metric in words, or a dash while there is none.
func shown(m machine.Machine, name string) string { return cmp.Or(known(m, name), unknown) }

// Said is something in words, which may not be known yet.
type Said struct {
	Reading bool   `json:"reading,omitempty"`
	Says    string `json:"says,omitempty"`
}

// read is a metric in words, once it is read.
func read(m machine.Machine, name string) Said {
	if pending(m, name) {
		return Said{Reading: true}
	}
	return Said{Says: shown(m, name)}
}

// share is a percentage from 0 to 1.
func share(m machine.Machine, name string) float64 {
	percent, _ := m.Number(name)
	return min(max(percent/100, 0), 1)
}
