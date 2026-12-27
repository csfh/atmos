package pages

import (
	"github.com/csfh/atmos/backend/internal/charts"
	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/machine"
)

// draws is what each drawing shows. Those without one are only about the window itself.
var draws = map[drawing]func(machine.Machine) any{
	overview:    drawings.Overview,
	vitals:      drawings.Vitals,
	quick:       drawings.Quick,
	threads:     drawings.Threads,
	memory:      drawings.Memory,
	windows:     drawings.Windows,
	desktop:     drawings.Desktop,
	themes:      drawings.Themes,
	wallpapers:  drawings.Wallpapers,
	iconSets:    drawings.IconSets,
	accents:     drawings.Accents,
	thisMachine: drawings.Machine,
	arrangement: drawings.Arrangement,
	span:        func(m machine.Machine) any { return charts.Chosen(m) },
	wellness:    func(m machine.Machine) any { return health(m) },
}
