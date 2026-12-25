package metrics

import (
	"cmp"
	"encoding/json"
	"fmt"
	"path"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "diagnostics.crashes", On: Every(15 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("path"), NumberColumn("times", Count), FlagColumn("notify")},
		Read:    crashes,
	})
	Offer(Action{
		Name: "diagnostics.notify_crashes", Takes: []Column{TextColumn("name"), FlagColumn("on")},
		Logs: func(_ *Host, a Args) string { return switched(a.Text("name"), a) },
		Run: func(h *Host, a Args) (string, error) {
			// It becomes the name of a file.
			name := a.Text("name")
			if name != path.Base(name) || name == "." || name == ".." || oneLine(name) != nil {
				return "", fmt.Errorf("%q isn't the name of a program", name)
			}
			// Omarchy counts those that it keeps silent about.
			silent := map[bool]string{true: "off", false: "on"}[a.Flag("on")]
			_, err := h.Do(Do{Name: "omarchy-crash-mute", Args: []string{"--", name, silent}})
			return "", err
		},
	})
}

// silentCrashes has a file for each program whose crashes Omarchy doesn't tell of.
const silentCrashes = omarchyState + "toggles/crash-ignore/"

// crash is one that systemd has recorded.
type crash struct {
	Time int64
	UID  json.Number
	Exe  string
}

// crashes are the programs of this user that crashed in the last 30 days, the latest first, and then those that
// Omarchy keeps silent about besides.
func crashes(h *Host) ([]Row, error) {
	if !h.Has("coredumpctl") {
		return nil, Absent("crashes aren't recorded")
	}
	account, err := passwd(h)
	if err != nil {
		return nil, err
	}
	out, err := h.Command("coredumpctl", "list", "--json=short", "--since=-30days")
	// It fails without any.
	if err != nil && !strings.Contains(err.Error(), "No coredumps found") {
		return nil, err
	}
	var all []crash
	if out != "" {
		if err := json.Unmarshal([]byte(out), &all); err != nil {
			return nil, fmt.Errorf("coredumpctl: %w", err)
		}
	}
	silent, err := h.List(h.Home(silentCrashes))
	if err != nil {
		return nil, err
	}
	slices.SortStableFunc(all, func(a, b crash) int { return cmp.Compare(b.Time, a.Time) })
	var rows []Row
	at := map[string]int{}
	for _, c := range all {
		// Omarchy goes by the name of the file, and tells of none that belong to others.
		if string(c.UID) != account[2] || !strings.HasPrefix(c.Exe, "/") {
			continue
		}
		name := path.Base(c.Exe)
		if i, had := at[name]; had {
			rows[i]["times"] = rows[i]["times"].(float64) + 1
			continue
		}
		at[name] = len(rows)
		file := c.Exe
		if under, ok := strings.CutPrefix(file, h.Home("")+"/"); ok {
			file = "~/" + under
		}
		rows = append(rows, Row{"name": name, "path": file, "times": 1.0, "notify": !slices.Contains(silent, name)})
	}
	for _, name := range silent {
		if _, had := at[name]; !had {
			rows = append(rows, Row{"name": name, "path": "", "times": 0.0, "notify": false})
		}
	}
	return rows, nil
}
