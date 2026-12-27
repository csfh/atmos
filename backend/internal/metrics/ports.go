package metrics

import (
	"cmp"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "network.listening", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("protocol"), NumberColumn("port", Count), TextColumn("address"), TextColumn("program"), TextColumn("app"), TextColumn("service"), FlagColumn("open")},
		Read:    listening,
	})
}

// serviceOf is the service in whose group of processes a socket was opened, as ss has it:
// `cgroup:/system.slice/system-cups.slice/cups.service` is cups. A container has a group of its own.
func serviceOf(group string) string {
	unit := group[strings.LastIndex(group, "/")+1:]
	if scope, ok := strings.CutSuffix(unit, ".scope"); ok {
		for begins, what := range map[string]string{"docker-": "Docker container", "libpod-": "Podman container"} {
			if strings.HasPrefix(scope, begins) {
				return what
			}
		}
		return ""
	}
	name, ok := strings.CutSuffix(unit, ".service")
	if !ok {
		return ""
	}
	// Of several started from one, such as sshd@4.
	name, _, _ = strings.Cut(name, "@")
	return strings.ReplaceAll(name, `\x2d`, "-")
}

// waiting is every socket that waits for others, as the kernel lists them, or "" if it doesn't. That is quickly
// read, while ss goes through all files that all programs have open to find whose they are.
func waiting(h *Host) string {
	var all strings.Builder
	for _, list := range []struct{ file, state string }{{"tcp", "0A"}, {"tcp6", "0A"}, {"udp", "07"}, {"udp6", "07"}} {
		text, err := h.Text("/proc/net/" + list.file) // without IPv6 two of them aren't there
		if err != nil {
			return ""
		}
		for l := range strings.Lines(text) {
			// 0: 0100007F:B559 00000000:0000 0A … uid timeout inode, and a socket keeps its inode.
			if f := strings.Fields(l); len(f) > 9 && f[3] == list.state {
				fmt.Fprintln(&all, list.file, f[1], f[7], f[9])
			}
		}
	}
	return all.String()
}

// port is something that waits for others, as ss tells of it.
type port struct {
	protocol, number, address string
	// program is what waits there, with the app that it is if it is one, and service the service that it runs in. ss
	// names only the user's own programs. Of all others the kernel tells the service.
	program, app, service string
}

// portIn reads a line of ss.
func portIn(h *Host, line string, looks func(names ...string) look) (p port, ok bool) {
	f := strings.Fields(line)
	if len(f) < 6 {
		return port{}, false
	}
	address, number, _ := cutLast(f[4], ":")
	p.protocol, p.number = f[0], number
	// [fe80::1]%eth0:546 names the interface behind the bracket.
	address, _, _ = strings.Cut(address, "%")
	p.address = strings.Trim(address, "[]")
	// There may be a space in the name.
	if parts := strings.SplitN(line, `"`, 3); len(parts) == 3 {
		p.program = parts[1]
		if _, rest, ok := strings.Cut(parts[2], "pid="); ok {
			pid, _, _ := strings.Cut(rest, ",")
			p.program = programName(h, pid, p.program)
			p.app = looks(p.program, fileName(h, pid)).name
		}
	}
	if p.program == "" {
		for _, more := range f[6:] {
			if group, ok := strings.CutPrefix(more, "cgroup:"); ok {
				p.service = serviceOf(group)
			}
		}
	}
	return p, true
}

// local is whether only this machine reaches it.
func (p port) local() bool { return strings.HasPrefix(p.address, "127.") || p.address == "::1" }

// where is from where it is reached.
func (p port) where() string {
	switch {
	case p.local():
		return "This machine only"
	case p.address == "0.0.0.0" || p.address == "*" || p.address == "::":
		return "Everywhere"
	}
	return p.address
}

// listening lists the ports that something waits on.
func listening(h *Host) ([]Row, error) {
	out, err := h.CommandWhile(waiting(h), "ss", "-H", "-tulnp", "--cgroup")
	if err != nil {
		return nil, err
	}
	seen := map[string]Row{}
	named := map[string]bool{}
	looks := programLooks(h)
	for l := range strings.Lines(out) {
		p, ok := portIn(h, l, looks)
		number, err := strconv.ParseFloat(p.number, 64)
		if !ok || err != nil {
			continue
		}
		id := p.protocol + " " + p.number + " " + p.where()
		// Several may share a port.
		key := strings.TrimSpace(id + " " + p.program + p.service)
		named[id] = named[id] || key != id
		seen[key] = Row{
			"id": key, "protocol": strings.ToUpper(p.protocol), "port": number, "address": p.where(), "program": p.program, "app": p.app,
			"service": p.service, "open": !p.local(),
		}
	}
	var rows []Row
	for key, row := range seen {
		// One that has no name is another socket of those that do.
		if !named[key] {
			rows = append(rows, row)
		}
	}
	slices.SortFunc(rows, func(a, b Row) int {
		return cmp.Or(cmp.Compare(a["port"].(float64), b["port"].(float64)), strings.Compare(a["id"].(string), b["id"].(string)))
	})
	return rows, nil
}
