package metrics

import (
	"fmt"
	"path"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const hyprFolder = ".config/hypr"

var (
	// Lua cuts long paths off at the start: "...hypr/input.lua:4: unexpected symbol near '}'".
	luaPlace = regexp.MustCompile(`^((?:/|\.\.\.)[^:]*):(\d+): (.+)$`)
	// A .conf, as Hyprland was set up with before.
	confPlace = regexp.MustCompile(`^Config error in file (/.+?)(?: at line (\d+))?: (.+)$`)
	// Which functions led to the mistake, and where a module was looked for.
	aside    = regexp.MustCompile(`^(stack traceback:$|.+?:\d+: in |\[C\]: in |\.\.\.\s*\(|\(\.\.\.|no field package|no file ')`)
	fromFile = regexp.MustCompile(` from file '(/[^']+)'`)
)

// problem is one mistake: where it is, for people to read, in which file and line if Hyprland says so, and what it is.
type problem struct{ name, file, line, reason string }

// problemOf is what a line tells. Hyprland cuts off the start of a long path, which is found again among these files.
func problemOf(h *Host, line string, files []string) problem {
	place := luaPlace.FindStringSubmatch(line)
	if place == nil {
		place = confPlace.FindStringSubmatch(line)
	}
	if place == nil {
		return problem{reason: line}
	}
	p := problem{file: place[1], line: place[2], reason: strings.TrimSuffix(place[3], ":")}
	if rest, cut := strings.CutPrefix(p.file, "..."); cut {
		if at := slices.IndexFunc(files, func(file string) bool { return strings.HasSuffix(file, rest) }); at >= 0 {
			p.file = files[at]
		}
	}
	p.name = strings.TrimPrefix(p.file, h.Home(hyprFolder)+"/")
	if p.line != "" {
		p.name += ":" + p.line
	}
	return p
}

// title is where it is, for people. Those that name no file are numbered.
func (p problem) title() string {
	switch {
	case p.file == "" && p.name == "1":
		return "Hyprland's configuration"
	case p.file == "":
		return "Hyprland's configuration (" + p.name + ")"
	case p.line != "":
		return "Hyprland: " + strings.TrimSuffix(p.name, ":"+p.line) + ", line " + p.line
	}
	return "Hyprland: " + p.name
}

// configProblems are the mistakes in Hyprland's configuration. It tells them line by line, and one may take
// many: those are one row, and so is all that is wrong in one place. The file is told where it is the user's own.
func configProblems(h *Host, lines []string) []Row {
	var found []problem
	loose := 0
	files := ownConfig(h)
	for _, line := range lines {
		if from := fromFile.FindStringSubmatch(line); from != nil {
			files = append(files, from[1])
		}
	}
	// That a module can't be loaded is said by the one that wants it. What is wrong with it follows.
	loading := func(i int) bool {
		if !strings.Contains(lines[i], "error loading module") || i+1 == len(lines) {
			return false
		}
		return luaPlace.MatchString(strings.TrimSpace(lines[i+1]))
	}
	for i, line := range lines {
		line = strings.TrimSpace(line)
		if line == "" || loading(i) || aside.MatchString(line) {
			continue
		}
		p := problemOf(h, line, files)
		if p.file == "" {
			loose++
			p.name = fmt.Sprint(loose)
		}
		same := func(other problem) bool { return other.name == p.name }
		if at := slices.IndexFunc(found, same); at < 0 {
			found = append(found, p)
		} else if !strings.Contains(found[at].reason, p.reason) {
			found[at].reason += "; " + p.reason
		}
	}
	var rows []Row
	for _, p := range found {
		row := Row{"name": "Hyprland " + p.name, "title": p.title(), "reason": p.reason}
		if strings.HasPrefix(p.file, h.Home("")+"/") {
			row["file"] = p.file
		}
		rows = append(rows, row)
	}
	return rows
}

// ownConfig is the files of the user's configuration of Hyprland.
func ownConfig(h *Host) []string {
	names, _ := h.List(h.Home(hyprFolder))
	var files []string
	for _, name := range names {
		if ext := path.Ext(name); ext == ".lua" || ext == ".conf" {
			files = append(files, h.Home(hyprFolder+"/"+name))
		}
	}
	return files
}

// editProblem opens a file that something is wrong with in the user's editor, and no other.
func editProblem(h *Host, a Args) (string, error) {
	var lines []string
	if err := h.Hyprland("configerrors", &lines); err != nil {
		return "", err
	}
	file := a.Text("file")
	if !slices.ContainsFunc(configProblems(h, lines), func(row Row) bool { return row["file"] == file }) {
		return "", fmt.Errorf("nothing is wrong with %s any more", path.Base(file))
	}
	return "", h.Launch("omarchy-launch-editor", file)
}
