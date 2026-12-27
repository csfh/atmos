package metrics

import (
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
			TextColumn("name"), TextColumn("reason"), TextColumn("file").Optional(),
			// What is on a drive is where that is mounted, each on a line.
			TextColumn("holds").Optional(),
			// Of a full disk, what is left, and whether there is a way to see what takes up the rest.
			NumberColumn("free", Bytes).Optional(), FlagColumn("explorable").Optional(),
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
			return "", err
		}
		err = h.Edit(file, func(had string) (string, error) {
			if had != "" && !strings.HasPrefix(had, reportStart) {
				return "", errors.New("a file with that name already exists")
			}
			return report(h), nil
		})
		if err != nil {
			return "", err
		}
		return "Saved to " + file, nil
	}})
}

func failedServices(h *Host) []Row {
	var rows []Row
	for _, table := range []string{"services.system", "services.user"} {
		services, _ := h.Value(table)
		all, _ := services.([]Row)
		for _, s := range all {
			if s["failed"] == true {
				rows = append(rows, Row{"name": table + " " + s["name"].(string), "reason": "This service failed"})
			}
		}
	}
	return rows
}

// diskProblems are drives that are failing, with what is on them, and file systems that are nearly full.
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
		row := Row{"name": "disk " + d["device"].(string), "reason": wrong}
		var holds []string
		for _, m := range disks {
			if m["drive"] == d["device"] {
				holds = append(holds, m["path"].(string))
			}
		}
		if len(holds) > 0 {
			row["holds"] = strings.Join(holds, "\n")
		}
		rows = append(rows, row)
	}
	for _, m := range disks {
		if used := 100 * m["used"].(float64) / m["size"].(float64); used > 95 {
			row := Row{"name": "disk " + m["path"].(string), "reason": fmt.Sprintf("%.0f %% full", used), "free": m["free"]}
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

// driveProblem says which drive is failing, since few know what theirs is called, and what to do.
func driveProblem(d Row) string {
	name, health := d["model"].(string), d["health"].(string)
	if name == "" {
		name = "This drive"
	}
	switch what, why, _ := strings.Cut(health, ": "); {
	case what == "Too hot":
		return name + " is too hot"
	case what != "Failing":
		return ""
	case why != "":
		return name + " is failing: " + why + ". Copy what matters off it soon."
	}
	return name + " is failing. Copy what matters off it soon."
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
	text := b.String()
	if account, err := passwd(h); err == nil { // in paths
		text = strings.ReplaceAll(strings.ReplaceAll(text, h.Home(""), "~"), "/"+account[0]+"/", "/…/")
	}
	return text
}
