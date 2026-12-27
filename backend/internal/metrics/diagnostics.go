package metrics

import (
	"cmp"
	"errors"
	"fmt"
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
			// It is only a metric that can't be read, which its title is. It is gone once nobody asks for that, and isn't
			// counted.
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
	Offer(Action{Name: "diagnostics.copy", Run: func(h *Host, _ Args) (string, error) {
		_, err := h.Do(Do{Name: "wl-copy", Input: report(h)})
		return "The report was copied to the clipboard.", err
	}})
	Offer(Action{Name: "diagnostics.save", Takes: []Column{TextColumn("file")}, Run: func(h *Host, a Args) (string, error) {
		file, err := chosen(h, a.Text("file"))
		if err != nil {
			return "", About("file", err)
		}
		err = h.Edit(file, func(had string) (string, error) {
			if had != "" && !strings.HasPrefix(had, reportStart) {
				return "", errors.New("a file with that name already exists")
			}
			return report(h), nil
		})
		return "Saved to " + file, About("file", err)
	}})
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
			path, used := m.Text("path"), math0(100*m.Number("used")/m.Number("size"))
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
	rows, err := h.Unread()
	if err != nil {
		return nil, err
	}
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

// reportStart tells a report from other files, which are not written over.
const reportStart = "# Atmos report\n\n"

// report is for a stranger who helps, so it has no names, addresses or serial numbers.
func report(h *Host) string {
	var b strings.Builder
	b.WriteString(reportStart)
	for _, line := range [][2]string{
		{"Omarchy", "system.omarchy"}, {"Channel", "system.channel"}, {"Kernel", "system.kernel"}, {"Machine", "hardware.model"},
		{"Processor", "hardware.processor"}, {"Memory", "memory.total"}, {"BIOS", "hardware.bios"}, {"Theme", "appearance.theme"},
		{"Restart needed", "system.restart_needed"},
	} {
		v, err := h.Value(line[1])
		if err != nil {
			v = err
		}
		fmt.Fprintf(&b, "- %s: %v\n", line[0], v)
	}
	graphics, _ := h.Value("hardware.graphics")
	cards, _ := graphics.([]Row)
	for _, c := range cards {
		driver := c["driver"]
		if version := c["version"]; version != nil {
			driver = fmt.Sprintf("%v %v", driver, version)
		}
		fmt.Fprintf(&b, "- Graphics: %v (%v)\n", c["name"], driver)
	}
	if version := packageVersion(h, "mesa"); version != "" {
		fmt.Fprintf(&b, "- Mesa: %s\n", version)
	}
	displays, _ := h.Value("displays.connected")
	screens, _ := displays.([]Row)
	for _, d := range screens {
		fmt.Fprintf(&b, "- Display: %v at scale %v\n", d["mode"], d["scale"])
	}
	b.WriteString("\n## Problems\n\n")
	found, err := problems(h)
	switch {
	case err != nil:
		fmt.Fprintf(&b, "%v\n", err)
	case len(found) == 0:
		b.WriteString("None found.\n")
	}
	for _, p := range found {
		fmt.Fprintf(&b, "- %v: %v\n", p["name"], p["reason"])
	}
	if checked, err := rollcall(h); err == nil && len(checked) > 0 {
		b.WriteString("\n## Hardware check\n\n")
		for _, c := range checked {
			fmt.Fprintf(&b, "- %v: %v, %v\n", c["part"], c["result"], c["about"])
		}
	}
	text := strings.ReplaceAll(b.String(), h.Home(""), "~")
	if account, err := passwd(h); err == nil { // in other paths
		text = strings.ReplaceAll(text, "/"+account[0]+"/", "/…/")
	}
	return text
}
