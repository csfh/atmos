package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// ofUseElsewhere are the values that are often needed in a terminal or in a report.
var ofUseElsewhere = []string{
	"network.address", "network.gateway", "network.dns_servers", "hardware.processor", "hardware.mainboard",
	"hardware.bios", "drivers.mesa", "system.omarchy", "system.kernel", "accounts.user", "security.ssh_command",
}

// showFact is what nobody can change.
func (i Item) showFact(m machine.Machine, of metric.Metric, said string, out *view.Item) {
	out.Value = said
	if slices.Contains(ofUseElsewhere, of.Name) && said != "" {
		out.Copies, out.Copying = said, "Copy "+words.Within(i.label)
	}
	if of.Name == "battery.charge" {
		out.Meter = drawings.Charge(m)
	}
}
