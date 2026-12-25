package metrics

import (
	"fmt"
	"path"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "hooks.scripts", On: Every(5 * time.Second), Key: "path",
		Columns: []Column{TextColumn("path"), TextColumn("name"), TextColumn("event"), FlagColumn("on")},
		Read:    hooks,
	})
	Offer(Action{Name: "hooks.set", Takes: []Column{TextColumn("path"), FlagColumn("on")}, Logs: func(_ *Host, a Args) string { return switched(a.Text("path"), a) }, Run: setHook})
	Offer(Action{Name: "hooks.edit", Takes: []Column{TextColumn("path")}, Run: func(h *Host, a Args) (string, error) {
		if _, err := findHook(h, a.Text("path")); err != nil {
			return "", err
		}
		return "", h.Launch("omarchy-launch-editor", h.Home(hookFolder+"/"+a.Text("path")))
	}})
	Offer(Action{Name: "hooks.remove", Takes: []Column{TextColumn("path")}, Logs: func(h *Host, a Args) string {
		hook, _ := findHook(h, a.Text("path"))
		name, _ := hook["name"].(string)
		return name
	}, Run: func(h *Host, a Args) (string, error) {
		if _, err := findHook(h, a.Text("path")); err != nil {
			return "", err
		}
		return "", slowly(h, "gio", "trash", h.Home(hookFolder+"/"+a.Text("path")))
	}})
	Offer(Action{Name: "hooks.open_folder", Run: func(h *Host, _ Args) (string, error) {
		return "", openFolder(h, h.Home(hookFolder))
	}})
}

const hookFolder = ".config/omarchy/hooks"

// hooks lists the scripts Omarchy runs after something happens. A .sample is off.
func hooks(h *Host) ([]Row, error) {
	names, err := h.List(h.Home(hookFolder))
	if err != nil {
		return nil, err
	}
	var rows []Row
	add := func(at, event string) {
		name := strings.TrimSuffix(path.Base(at), ".sample")
		rows = append(rows, Row{"path": at, "name": name, "event": event, "on": !strings.HasSuffix(at, ".sample")})
	}
	for _, name := range names {
		event, isFolder := strings.CutSuffix(name, ".d")
		if !isFolder {
			add(name, strings.TrimSuffix(name, ".sample"))
			continue
		}
		scripts, err := h.List(h.Home(hookFolder + "/" + name))
		if err != nil {
			return nil, err
		}
		for _, script := range scripts {
			add(name+"/"+script, event)
		}
	}
	sortRows(rows, "event", "name")
	return rows, nil
}

func findHook(h *Host, at string) (Row, error) {
	rows, err := hooks(h)
	if err != nil {
		return nil, err
	}
	for _, r := range rows {
		if r["path"] == at {
			return r, nil
		}
	}
	return nil, fmt.Errorf("there is no hook %q", at)
}

func setHook(h *Host, a Args) (string, error) {
	hook, err := findHook(h, a.Text("path"))
	if err != nil || hook["on"] == a.Flag("on") {
		return "", err
	}
	from := h.Home(hookFolder + "/" + a.Text("path"))
	to := from + ".sample"
	if a.Flag("on") {
		to = strings.TrimSuffix(from, ".sample")
	}
	if h.Exists(to) {
		return "", fmt.Errorf("a script called %s already exists", path.Base(to))
	}
	return "", h.Rename(from, to)
}
