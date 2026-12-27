package metrics

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// The first Atmos, written in QML, wrote into the user's own files, between lines with `atmos:NAME begin` and
// `atmos:NAME end`. This one has atmos.lua, where each line ends in the setting that it is for. Only what is marked goes.
var (
	markedFiles = []string{
		"hypr/input.lua", "hypr/looknfeel.lua", "hypr/monitors.lua", "hypr/autostart.lua", "hypr/bindings.lua",
		oldEnvironment,
	}
	wholeFiles = []string{
		".config/hypr/atmos_layout.lua", ownSettings, ".config/atmos/settings.json", formerWindowFile, ".config/atmos/channel",
		pipewireFile, desktopFile, omarchyState + "atmos-favorites.json", omarchyState + "atmos-presentation.json",
		lensFile, // how each webcam was set, for when it is plugged in again
	}
	// lockFolders have the empty files that the first one left next to everything that it wrote.
	lockFolders = []string{
		".config", ".config/atmos", ".config/hypr", ".config/omarchy", ".config/environment.d", omarchyState, omarchyState + "toggles/hypr",
	}
)

const (
	oldEnvironment = "environment.d/10-atmos.conf"
	layoutRequire  = `require("hypr.atmos_layout")`
)

// resetFiles is what becomes of the user's files. hyprland.lua comes first: Hyprland reloads on every write, and must
// not look for a file that has just gone.
func resetFiles(h *Host) ([]fileChange, error) {
	own := h.Home(hyprFile)
	text, err := h.Text(own)
	if err != nil {
		return nil, err
	}
	rest, names, err := unmarked(own, text)
	if err != nil {
		return nil, err
	}
	goes := onlyTheWindow(rest)
	all, err := resetMain(h, goes)
	if err != nil {
		return nil, err
	}
	switch {
	case goes && h.Exists(own):
		all = append(all, fileChange{path: own, does: "remove"})
	case !goes && names != nil:
		all = append(all, takenOut(own, rest, names))
	}
	marked, err := resetMarked(h)
	return slices.Concat(all, marked, resetWhole(h)), err
}

// resetMain takes the lines out of hyprland.lua that load the files of Atmos. That of its settings stays while the
// file does.
func resetMain(h *Host, settingsGo bool) ([]fileChange, error) {
	file := h.Home(hyprMain)
	text, err := h.Text(file)
	if err != nil {
		return nil, err
	}
	var kept strings.Builder
	for line := range strings.Lines(text) {
		if l := strings.TrimSpace(line); l != layoutRequire && (l != hyprRequire || !settingsGo) {
			kept.WriteString(line)
		}
	}
	rest := kept.String()
	if rest == text {
		return nil, nil
	}
	// Atmos leaves a line free above its own, which is the last.
	if strings.HasSuffix(rest, "\n\n") {
		rest = strings.TrimRight(rest, "\n") + "\n"
	}
	return []fileChange{{file, "stop loading the Atmos files", rest}}, nil
}

// resetMarked takes what is marked out of the files that are the user's own.
func resetMarked(h *Host) (all []fileChange, err error) {
	for _, name := range markedFiles {
		file := h.Home(".config/" + name)
		text, err := h.Text(file)
		if err != nil {
			return nil, err
		}
		rest, names, err := unmarked(file, text)
		switch {
		case err != nil:
			return nil, err
		case names == nil:
		case name == oldEnvironment && strings.TrimSpace(rest) == "": // it was made for nothing else
			all = append(all, fileChange{path: file, does: "remove"})
		default:
			all = append(all, takenOut(file, rest, names))
		}
	}
	return all, nil
}

// resetWhole removes the files that only Atmos wrote.
func resetWhole(h *Host) (all []fileChange) {
	files := make([]string, len(wholeFiles))
	for i, name := range wholeFiles {
		files[i] = h.Home(name)
	}
	files = slices.Concat(files,
		filesIn(h, profileFolder, func(string, string) bool { return true }),
		filesIn(h, ".config/autostart", func(_, text string) bool { return strings.Contains(text, madeByAtmos+"\n") }),
		filesIn(h, ".config/systemd/user", func(name, text string) bool {
			return strings.TrimSuffix(name, filepath.Ext(name)) == reminder && strings.Contains(text, "# Written by Atmos.\n")
		}))
	for _, file := range files {
		if info, err := os.Stat(h.Path(file)); err == nil && info.Mode().IsRegular() {
			all = append(all, fileChange{path: file, does: "remove"})
		}
	}
	return all
}

func takenOut(path, rest string, names []string) fileChange {
	return fileChange{path, "remove the Atmos settings for " + strings.Join(names, ", "), rest}
}

// filesIn are those in a folder of the user's that are wanted, by their name and what is in them.
func filesIn(h *Host, folder string, wanted func(name, text string) bool) []string {
	var all []string
	names, _ := h.List(h.Home(folder))
	for _, name := range names {
		file := filepath.Join(h.Home(folder), name)
		if text, err := h.Text(file); err == nil && wanted(name, text) {
			all = append(all, file)
		}
	}
	return all
}

func lockFiles(h *Host) []string {
	var all []string
	for _, folder := range lockFolders {
		all = append(all, filesIn(h, folder, func(name, text string) bool { return strings.HasSuffix(name, ".atmos.lock") && text == "" })...)
	}
	return all
}

// blankAtEnd is how many lines without anything on them are the last ones.
func blankAtEnd(lines []string) int {
	many := 0
	for _, line := range slices.Backward(lines) {
		if strings.TrimSpace(line) != "" {
			break
		}
		many++
	}
	return many
}

// unmarked is a text without what is marked as Atmos's, and the names of that. A block without an end is an error:
// where the user's own lines begin again can't be known.
func unmarked(path, text string) (rest string, names []string, err error) {
	var kept []string
	open, after := "", false // the block that a line is in, and whether it is the first since one
	for line := range strings.Lines(text) {
		line = strings.TrimSuffix(line, "\n")
		blank := strings.TrimSpace(line) == ""
		name, edge := markOn(line)
		switch {
		case open != "":
			if edge == "end" && name == open {
				open, after = "", true
			}
		case edge == "begin":
			names, open = append(names, name), name
			kept = kept[:len(kept)-blankAtEnd(kept)]
		case edge == "line":
			names = append(names, name)
		case after && blank:
		default:
			if after && len(kept) > 0 {
				kept = append(kept, "")
			}
			kept, after = append(kept, line), false
		}
	}
	switch {
	case open != "":
		return "", nil, fmt.Errorf("%s has a line with atmos:%s begin but none with its end, so nothing was changed. Fix that by hand first", path, open)
	case names == nil:
		return text, nil, nil
	case len(kept) == 0:
		return "", names, nil
	}
	return strings.Join(kept, "\n") + "\n", names, nil
}

// markOn is what a line is marked with: the "begin" or the "end" of a block, alone in a comment, or the setting that
// this "line" is for.
func markOn(line string) (name, edge string) {
	if at := strings.LastIndex(line, hyprMark); at >= 0 && strings.TrimSpace(line[:at]) != "" {
		if name := strings.TrimSpace(line[at+len(hyprMark):]); name != "" && !strings.ContainsAny(name, " \t") {
			return name, "line"
		}
	}
	line = strings.TrimSpace(line)
	comment, lua := strings.CutPrefix(line, "--")
	if !lua {
		var ok bool
		if comment, ok = strings.CutPrefix(line, "#"); !ok {
			return "", ""
		}
	}
	words := strings.Split(strings.TrimSpace(comment), " ")
	name, ours := strings.CutPrefix(words[0], "atmos:")
	if ours && len(words) == 2 && slices.Contains([]string{"begin", "end"}, words[1]) {
		return name, words[1]
	}
	return "", ""
}

// onlyTheWindow is whether nothing is left of atmos.lua but the rules for the window of the first Atmos.
func onlyTheWindow(text string) bool {
	for line := range strings.Lines(text) {
		line = strings.TrimSpace(line)
		if line != "" && !strings.HasPrefix(line, "--") && !strings.HasPrefix(line, `o.window("dev.csfh.atmos"`) {
			return false
		}
	}
	return true
}
