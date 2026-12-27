package metrics

import (
	"cmp"
	"fmt"
	"math"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		// The window has their number on every page, and looking takes a while. After a change it is
		// looked again at once.
		Name: "diagnostics.problems", On: Every(15 * time.Second), Key: "name",
		Columns: []Column{
			TextColumn("name"), TextColumn("title"), TextColumn("reason"), TextColumn("file").Optional(),
			// The table that has it, and the key of its row there.
			TextColumn("table").Optional(), TextColumn("row").Optional(),
			// Of a service, what else happens as it is started.
			TextColumn("starting").Optional(),
			// It is only a metric that can't be read, which the title names. It is told while somebody watches that, and
			// isn't counted.
			FlagColumn("unread").Optional(),
			// What to do about it.
			TextColumn("advice").Optional(),
			// How full a disk is, what is left, and whether there is a way to see what takes up the rest.
			NumberColumn("used", Percent).Optional(), NumberColumn("free", Bytes).Optional(), FlagColumn("explorable").Optional(),
			// Whether somebody knows of it, and it isn't counted.
			FlagColumn("ignored").Optional(),
		},
		Read: problems,
	})
	Offer(Action{Name: "diagnostics.edit", Takes: []Column{TextColumn("file")}, Run: editProblem})
}

func failedServices(h *Host) []Row {
	var rows []Row
	for _, table := range []string{"services.system", "services.user"} {
		services, _ := h.Value(table)
		all, _ := services.([]Row)
		for _, s := range all {
			if s["failed"] == true {
				row := Row{"name": table + " " + s.Text("name"), "title": s["title"], "table": table, "row": s["name"], "reason": "This service failed"}
				say(row, "starting", s.Text("starting"))
				rows = append(rows, row)
			}
		}
	}
	return rows
}

// diskProblems are drives that are failing and file systems that are nearly full.
func diskProblems(h *Host) []Row {
	var rows []Row
	drives, _ := h.Value("disks.drives")
	all, _ := drives.([]Row)
	mounted, _ := h.Value("disks.mounted")
	disks, _ := mounted.([]Row)
	for _, d := range all {
		wrong := driveProblem(d)
		if wrong == "" {
			continue
		}
		device := d.Text("device")
		row := Row{"name": "disk " + device, "title": device, "table": "disks.drives", "row": device, "reason": wrong}
		if d.Text("health") == healthFailing {
			row["advice"] = "Copy what matters off it soon."
			// Few know which of their files are on which drive.
			if holds, _ := d["holds"].([]string); len(holds) > 0 {
				row["advice"] = "Back up " + strings.Join(holds, ", ") + " soon."
			}
		}
		rows = append(rows, row)
	}
	for _, m := range disks {
		if m.Flag("full") {
			path, used := m.Text("path"), math.Round(100*m.Number("used")/m.Number("size"))
			row := Row{
				"name": "disk " + path, "title": m["title"], "table": "disks.mounted", "row": path,
				"reason": fmt.Sprintf("%.0f%% full", used), "used": used, "free": m["free"],
			}
			if m["explorable"] == true {
				row["explorable"] = true
			}
			rows = append(rows, row)
		}
	}
	return rows
}

// problems is what is wrong now: readings that fail, services that crashed, disks that are
// failing or full, and settings Hyprland complains about.
func problems(h *Host) ([]Row, error) {
	rows := h.Unread()
	for _, row := range rows {
		row["title"], row["unread"] = row["name"], true
	}
	rows = slices.Concat(rows, failedServices(h), diskProblems(h))
	var complaints []string
	if h.Hyprland("configerrors", &complaints) == nil {
		rows = append(rows, configProblems(h, complaints)...)
	}
	known, err := ignoredProblems(h)
	for _, row := range rows {
		if slices.Contains(known, problemKey(row)) {
			row["ignored"] = true
		}
	}
	sortRows(rows, "name")
	return rows, err
}

// driveProblem says which drive is failing, since few know what theirs is called.
func driveProblem(d Row) string {
	name, health, why := cmp.Or(d.Text("model"), "This drive"), d.Text("health"), d.Text("why")
	switch {
	case health == healthHot:
		return name + " is too hot"
	case health != healthFailing:
		return ""
	case why != "":
		return name + " is failing: " + why
	}
	return name + " is failing"
}
