package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Interfaces are the connections of the machine to networks. What containers use comes after what this machine is
// connected with, and the inner ends of containers are left out.
func Interfaces(m machine.Machine) []view.Entry {
	var mine, containers []metric.Row
	for _, r := range m.Rows("network.interfaces") {
		// The inner ends of containers, and VPNs that are off, which have a switch of their own.
		if r.Text("state") == "unmanaged" && r.Text("address") == "" {
			continue
		}
		if r.Text("kind") == "Bridge" {
			containers = append(containers, r)
		} else {
			mine = append(mine, r)
		}
	}
	var out []view.Entry
	for _, r := range append(mine, containers...) {
		out = append(out, iface(r))
	}
	return out
}

func iface(r metric.Row) view.Entry {
	name, kind := r.Text("name"), r.Text("kind")
	if kind == "Bridge" && (strings.HasPrefix(name, "docker") || strings.HasPrefix(name, "br-")) {
		kind = "Docker network"
	}
	// The device of a Docker network is named after an id, which says nothing.
	called, device := name, ""
	if network, ok := r["network"].(string); ok {
		called, device = network, name
	}
	connection := r.Text("connection")
	if connection == name {
		connection = ""
	}
	return view.Entry{
		Key:    name,
		Title:  view.Details(kind, called).String(),
		Detail: view.Details(device, connection, r.Text("hardware")),
		Value:  ifaceValue(r),
	}
}

// ifaceValue is the address of a connection, or what it is when there is none.
func ifaceValue(r metric.Row) string {
	state, kind := r.Text("state"), r.Text("kind")
	switch {
	case r.Text("address") != "":
		return r.Text("address")
	case state == "unavailable" && kind == "Ethernet":
		return "No cable"
	case state == "unavailable" && kind == "Wi-Fi":
		return "Off"
	case state == "disconnected":
		return "Not connected"
	}
	return words.Titled(state)
}
