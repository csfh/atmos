package metrics

import (
	"errors"
	"fmt"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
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
