package rows

import (
	"cmp"
	"fmt"
	"net"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// usualPorts are what a port is for, where it isn't one of the user's own programs that has it.
var usualPorts = map[int]string{
	22: "SSH", 53: "DNS", 67: "DHCP", 68: "DHCP", 546: "DHCP", 547: "DHCP", 80: "a web server", 443: "a web server",
	123: "time", 631: "printing", 5353: "device discovery", 5355: "device discovery", 41641: "Tailscale",
	51820: "WireGuard",
}

// portGroup is a program with the ports that it listens on, and the protocols of them.
type portGroup struct {
	row       metric.Row
	ports     []int
	protocols []string
}

// Ports are what listens for others. A program that waits for others is no trouble in itself. It is one where nothing
// keeps them off. What is open comes first. A program is there once for each reach, as a game has dozens of ports, and
// they come and go. Of others' programs only the service is known.
func Ports(m machine.Machine) []view.Entry {
	unguarded := m.Off("security.firewall")
	all := slices.Clone(m.Rows("network.listening"))
	slices.SortStableFunc(all, func(a, b metric.Row) int {
		return cmp.Or(
			cmp.Compare(boolInt(!a.Flag("open")), boolInt(!b.Flag("open"))),
			cmp.Compare(boolInt(a.Text("address") != "Everywhere"), boolInt(b.Text("address") != "Everywhere")),
			strings.Compare(strings.ToLower(owner(a)), strings.ToLower(owner(b))),
		)
	})
	var groups []portGroup
	for _, r := range all {
		port, protocol := int(r.Number("port")), r.Text("protocol")
		at := slices.IndexFunc(groups, func(g portGroup) bool { return sameListener(g.row, r) })
		if at < 0 {
			groups = append(groups, portGroup{row: r, ports: []int{port}, protocols: []string{protocol}})
			continue
		}
		g := &groups[at]
		if !slices.Contains(g.ports, port) {
			g.ports = append(g.ports, port)
		}
		if !slices.Contains(g.protocols, protocol) {
			g.protocols = append(g.protocols, protocol)
		}
	}
	var out []view.Entry
	for _, g := range groups {
		out = append(out, reach(g, unguarded))
	}
	return out
}

// owner is the program that listens, or else the service of it.
func owner(r metric.Row) string {
	if program := r.Text("program"); program != "" {
		return program
	}
	return r.Text("service")
}

// sameListener is whether a row is the same program, reach and address as another. The ports that nobody is known to
// have may be of different programs, and stay apart.
func sameListener(had, r metric.Row) bool {
	same := had.Text("program") == r.Text("program") && had.Text("service") == r.Text("service") &&
		had.Flag("open") == r.Flag("open") && had.Text("address") == r.Text("address")
	return same && (owner(r) != "" || had.Number("port") == r.Number("port"))
}

func reach(g portGroup, unguarded bool) view.Entry {
	r := g.row
	slices.Sort(g.ports)
	slices.Sort(g.protocols)
	usual := ""
	if len(g.ports) == 1 {
		usual = usualPorts[int(r.Number("port"))]
	}
	// One for all that listen, not one of this machine. No program has that by chance.
	shared := false
	if ip := net.ParseIP(r.Text("address")); ip != nil {
		shared = ip.IsMulticast()
	}
	program, whatFor := listener(r, usual, shared)
	everywhere := r.Flag("open") && r.Text("address") == "Everywhere"
	value, span := portValue(g.ports)
	key := r.Text("id")
	if owner(r) != "" {
		key = owner(r) + " " + r.Text("address")
	}
	return view.Entry{
		Key: key, Title: program, Mark: view.Reach(r.Flag("open")), Value: value,
		Detail: view.Details(whatFor, reachFrom(r, shared, unguarded), strings.Join(g.protocols, " and "), span),
		Alert:  everywhere && unguarded,
	}
}

// listener is the program that listens, and what it is for, where that isn't the program's own.
func listener(r metric.Row, usual string, shared bool) (string, string) {
	program, service := r.Text("program"), r.Text("service")
	switch {
	case program != "":
		what := ""
		if shared {
			what = words.Capital(usual)
		}
		name, _ := knownAs(r.Text("app"), program)
		return name, what
	case service != "":
		// Few know what is behind a name such as "avahi-daemon". That of "sshd" says it.
		if strings.Contains(strings.ToLower(service), strings.ToLower(usual)) {
			usual = ""
		}
		return service, words.Capital(usual)
	case usual != "":
		return "A system program, usually " + usual, ""
	}
	return "A system program", ""
}

// reachFrom is who can reach a port.
func reachFrom(r metric.Row, shared, unguarded bool) string {
	open := r.Flag("open")
	everywhere := open && r.Text("address") == "Everywhere"
	switch {
	case everywhere && unguarded:
		return "Open to the network, and the firewall is off"
	case everywhere:
		return "Open to the network"
	case !open:
		return "This machine only"
	case shared:
		return "Open to the network"
	}
	return "Open at " + r.Text("address")
}

// portValue is the ports of a program: each by its number, or how many there are, with the range they are in.
func portValue(ports []int) (string, string) {
	switch len(ports) {
	case 1:
		return fmt.Sprintf("Port %d", ports[0]), ""
	case 2:
		return fmt.Sprintf("Ports %d and %d", ports[0], ports[1]), ""
	}
	// More of them would be in the way, and say little.
	return fmt.Sprintf("%d ports", len(ports)), fmt.Sprintf("%d to %d", ports[0], ports[len(ports)-1])
}

// boolInt is 1 for true and 0 for false, so that things sort by it.
func boolInt(yes bool) int {
	if yes {
		return 1
	}
	return 0
}
