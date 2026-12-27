package metrics

import (
	"path"
	"strconv"
	"strings"
	"syscall"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "disks.mounted", On: Every(10 * time.Second), Key: "path",
		Columns: []Column{
			TextColumn("path"), TextColumn("title"), TextColumn("device"), TextColumn("kind"), NumberColumn("size", Bytes), NumberColumn("used", Bytes),
			NumberColumn("free", Bytes), FlagColumn("full"), FlagColumn("explorable").Optional(), FlagColumn("encrypted").Optional(), TextColumn("drive").Optional(),
		},
		Read: mounts,
	})
}

// fileSystems are those that df prints, by their device.
func fileSystems(out string) map[string]Row {
	by := map[string]Row{}
	for l := range strings.Lines(out) {
		f := strings.Fields(l)
		if len(f) < 6 || f[0] == "Filesystem" {
			continue
		}
		bytes, err1 := strconv.ParseFloat(f[2], 64)
		used, err2 := strconv.ParseFloat(f[3], 64)
		free, err3 := strconv.ParseFloat(f[4], 64)
		if err1 != nil || err2 != nil || err3 != nil || bytes == 0 {
			continue
		}
		at := strings.Join(f[5:], " ")
		if had := by[f[0]]; had == nil || len(at) < len(had.Text("path")) {
			title, _ := mountTitle(at)
			by[f[0]] = Row{"path": at, "title": title, "device": f[0], "kind": f[1], "size": bytes, "used": used, "free": free, "full": used > 0.95*bytes}
		}
	}
	return by
}

// mountTitle is what is kept where a file system is mounted, or the name of its folder, which for a stick is the stick's
// own. named is whether it is such a name.
func mountTitle(at string) (title string, named bool) {
	switch at {
	case "/":
		return "System", false
	case "/home":
		return "Home folders", false
	case "/boot", "/efi", "/boot/efi":
		return "Startup files", false
	}
	return path.Base(at), true
}

// mounts lists file systems once each, by the shortest path: btrfs mounts one many times.
func mounts(h *Host) ([]Row, error) {
	out, err := h.Command("df", "-B1", "--output=source,fstype,size,used,avail,target", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs", "-x", "overlay")
	if out == "" && err != nil { // it also complains about places it may not look
		return nil, err
	}
	var rows []Row
	has := h.Has(diskMap)
	drives, _ := blocks(h) // without it, or for one that isn't on a drive of this machine, nothing is said of either
	for _, row := range fileSystems(out) {
		for _, drive := range drives {
			if found, encrypted := holding([]block{drive}, row.Text("path")); found {
				row["encrypted"], row["drive"] = encrypted, drive.Name
				break
			}
		}
		// Not all can be looked into: that which starts the machine is mostly the administrator's.
		if has && syscall.Access(h.Path(row.Text("path")), readAndEnter) == nil {
			row["explorable"] = true
		}
		rows = append(rows, row)
	}
	sortRows(rows, "path")
	return rows, nil
}
