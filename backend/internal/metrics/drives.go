package metrics

import (
	"maps"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		// As often as what is on them, so that a stick shows up in both lists at once.
		Name: "disks.drives", On: Every(10 * time.Second), Key: "device",
		Columns: []Column{
			TextColumn("device"), TextColumn("model"), NumberColumn("size", Bytes), TextColumn("kind"), FlagColumn("ejects").Optional(),
			// What it says of itself: why it is failing, and whether that is anything to worry about.
			TextColumn("health"), TextColumn("why").Optional(), FlagColumn("alert"),
			// What is on it, by the titles of disks.mounted, with quotes around what somebody else has named.
			ListColumn("holds"),
			NumberColumn("temperature", Celsius).Optional(), NumberColumn("worn", Percent).Optional(), NumberColumn("hours", Count).Optional(),
			NumberColumn("written", Bytes).Optional(),
		},
		Read: drives,
	})
}

// drives lists whole disks with what they say about their own health, which UDisks may ask.
func drives(h *Host) ([]Row, error) {
	all, err := blocks(h)
	if err != nil {
		return nil, err
	}
	health := diskHealth(h)
	mounted, _ := h.Value("disks.mounted") // without it, nothing is said of what is on them
	disks, _ := mounted.([]Row)
	var rows []Row
	for _, d := range all {
		if d.Type != "disk" || d.Size == 0 || strings.HasPrefix(d.Name, "zram") || strings.HasPrefix(d.Name, "loop") {
			continue
		}
		kind := map[string]string{"nvme": "NVMe SSD", "usb": "USB"}[d.Tran]
		switch {
		case kind != "":
		case d.Rota:
			kind = "Hard disk"
		default:
			kind = "SSD"
		}
		row := Row{"device": d.Name, "model": strings.TrimSpace(d.Model), "size": d.Size, "kind": kind, "health": healthUnknown, "ejects": d.ejects(), "holds": heldBy(d.Name, disks)}
		maps.Copy(row, health[d.Name])
		row["alert"] = driveProblem(row) != ""
		rows = append(rows, row)
	}
	sortRows(rows, "device")
	return rows, nil
}

// heldBy is what a drive has on it, for a sentence.
func heldBy(drive string, disks []Row) []string {
	holds := []string{}
	for _, m := range disks {
		if m["drive"] != drive {
			continue
		}
		title, named := mountTitle(m.Text("path"))
		if named {
			title = "“" + title + "”"
		}
		holds = append(holds, title)
	}
	return holds
}
