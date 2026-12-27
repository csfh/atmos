package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Vpns are the VPNs of the machine, each of which can be connected to or left.
func Vpns(m machine.Machine) []view.Entry {
	return each(m, "network.vpns", func(r metric.Row) view.Entry {
		id, kind := r.Text("id"), r.Text("kind")
		if kind == r.Text("name") {
			kind = ""
		}
		flip := func(on bool) view.Call {
			return view.Run("network.vpn", view.Args{"id": id, "on": on}, id)
		}
		return view.Entry{
			Key: id, Title: r.Text("name"), Detail: view.Details(kind, r.Text("needs")),
			Switch: flips("Connected", r.Flag("on"), flip),
		}
	})
}
