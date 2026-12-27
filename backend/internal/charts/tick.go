package charts

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// tick is a value on the scale, which has no digits that say nothing: "20 W", not "20.0 W".
func tick(unit metric.Unit, value float64) string {
	said := words.Number(unit, value)
	end := strings.IndexFunc(said, func(r rune) bool { return !strings.ContainsRune("0123456789.,", r) })
	if end < 0 {
		end = len(said)
	}
	number, name := said[:end], said[end:]
	if strings.Contains(number, ".") {
		number = strings.TrimRight(strings.TrimRight(number, "0"), ".")
	}
	return number + name
}
