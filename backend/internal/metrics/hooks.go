package metrics

import (
	"bytes"
	"cmp"
	"errors"
	"fmt"
	"path"
	"regexp"
	"slices"
	"strings"
	"syscall"
	"time"
	"unicode"
	"unicode/utf8"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "hooks.scripts", On: Every(5 * time.Second), Key: "path",
		Columns: []Column{TextColumn("path"), TextColumn("name"), TextColumn("title"), TextColumn("event"), FlagColumn("on")},
		Read:    hooks,
	})
	Offer(Action{
		Name: "hooks.set", Takes: []Column{TextColumn("path"), FlagColumn("on")}, Run: setHook,
		Changes: func(h *Host, a Args) (Effect, error) {
			hook, err := findHook(h, a.Text("path"))
			if err != nil {
				return Effect{}, err
			}
			does := turned("hooks.set", hook.Text("path"), hook.Flag("on"), true, a)
			does.OfCalled = hook.Text("title")
			return does, nil
		},
	})
	Offer(Action{Name: "hooks.edit", Takes: []Column{TextColumn("path")}, Run: func(h *Host, a Args) (string, error) {
		file, err := hookGiven(h, a)
		if err != nil {
			return "", err
		}
		return "", h.Launch("omarchy-launch-editor", file)
	}})
	Offer(Action{Name: "hooks.add", Takes: []Column{TextColumn("event"), TextColumn("file")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			name := path.Base(a.Text("file"))
			return Effect{Of: name, OfCalled: hookTitle(name), Undo: Back("hooks.remove", Args{"path": a.Text("event") + ".d/" + name})}, nil
		}, Run: addHook})
	Offer(Action{Name: "hooks.remove", Takes: []Column{TextColumn("path")}, Changes: func(h *Host, a Args) (Effect, error) {
		hook, err := findHook(h, a.Text("path"))
		if err != nil {
			return Effect{}, err
		}
		file := hookFile(h, hook.Text("path"), hook.Flag("on"))
		return Effect{Of: hook.Text("name"), OfCalled: hook.Text("title"), Undo: restored(file)}, nil
	}, Run: func(h *Host, a Args) (string, error) {
		file, err := hookGiven(h, a)
		if err != nil {
			return "", err
		}
		return "", throwAway(h, file)
	}})
	Offer(Action{Name: "hooks.open_folder", Run: func(h *Host, _ Args) (string, error) {
		return "", openFolder(h, h.Home(hookFolder))
	}})
}

const hookFolder = ".config/omarchy/hooks"

// asleep is what the name of a script ends with that is off. Its path in the list is without it, so that it stays the
// same script as it is turned on.
const asleep = ".sample"

// hooks lists the scripts Omarchy runs after something happens.
func hooks(h *Host) ([]Row, error) {
	names, err := h.List(h.Home(hookFolder))
	if err != nil {
		return nil, err
	}
	var rows []Row
	add := func(all []string, folder, event string) {
		for _, file := range all {
			name, off := strings.CutSuffix(file, asleep)
			if off && slices.Contains(all, name) { // the example that one was made from
				continue
			}
			rows = append(rows, Row{"path": folder + name, "name": name, "title": hookTitle(name), "event": cmp.Or(event, name), "on": !off})
		}
	}
	var loose []string
	for _, name := range names {
		event, isFolder := strings.CutSuffix(name, ".d")
		if !isFolder {
			loose = append(loose, name)
			continue
		}
		scripts, err := h.List(h.Home(hookFolder + "/" + name))
		if errors.Is(err, syscall.ENOTDIR) { // it runs none of those
			continue
		}
		if err != nil {
			return nil, err
		}
		add(scripts, name+"/", event)
	}
	add(loose, "", "")
	sortRows(rows, "event", "name")
	return rows, nil
}

// hookOrder is the number at the start of a script's name, which is only for their order.
var hookOrder = regexp.MustCompile(`^\d+-(.)`)

// hookTitle is what to call a script, by the name of its file.
func hookTitle(file string) string {
	name := hookOrder.ReplaceAllString(strings.TrimSuffix(strings.TrimSuffix(file, ".sh"), ".hook"), "$1")
	words := strings.FieldsFunc(name, func(r rune) bool { return r == '-' || r == '_' || unicode.IsSpace(r) })
	if len(words) == 0 {
		return file
	}
	first, size := utf8.DecodeRuneInString(words[0])
	words[0] = string(unicode.ToUpper(first)) + words[0][size:]
	return strings.Join(words, " ")
}

// hookGiven is the file of the hook that an action is about.
func hookGiven(h *Host, a Args) (string, error) {
	hook, err := findHook(h, a.Text("path"))
	return hookFile(h, hook.Text("path"), hook.Flag("on")), err
}

func hookFile(h *Host, at string, on bool) string {
	return h.Home(hookFolder+"/"+at) + either(on, "", asleep)
}

// findHook is the row of one, by its path or by that of its file.
func findHook(h *Host, at string) (Row, error) {
	rows, err := hooks(h)
	if err != nil {
		return nil, err
	}
	hook := rowOf(rows, "path", strings.TrimSuffix(at, asleep))
	if hook == nil {
		return nil, About("path", fmt.Errorf("there is no hook %q", at))
	}
	return hook, nil
}

var (
	hookEvent = regexp.MustCompile(`^[a-z0-9]+(-[a-z0-9]+)*$`)
	// interpreter is what a script says it is for.
	interpreter = regexp.MustCompile(`^#!\s*(?:\S*/env\s+(?:-S\s+)?)?(?:\S*/)?(\S+)`)
)

// addHook copies a script to where Omarchy runs it.
func addHook(h *Host, a Args) (string, error) {
	event := a.Text("event")
	if !hookEvent.MatchString(event) {
		return "", About("event", fmt.Errorf("there is no event %q", event))
	}
	file, err := chosenScript(h, event, a.Text("file"))
	if err != nil {
		return "", About("file", err)
	}
	return "", h.Run("omarchy-hook-install", event, file)
}

// chosenScript is the path of a file that can be a script for this event.
func chosenScript(h *Host, event, file string) (string, error) {
	file, err := chosen(h, file)
	if err != nil {
		return "", err
	}
	text, err := h.File(file)
	switch name := path.Base(file); {
	case err != nil:
		return "", err
	case len(text) > 1<<20 || bytes.ContainsRune(text, 0):
		return "", errors.New("this file isn't a script")
	// The name isn't looked at: an example would be off, and what begins with a dot would never run.
	case strings.HasPrefix(name, ".") || strings.HasSuffix(name, asleep):
		return "", fmt.Errorf("a script called %s wouldn't run, so give it another name", name)
	default:
		// Omarchy runs all of them so, whatever they say.
		if of := interpreter.FindSubmatch(text); of != nil && string(of[1]) != "bash" && string(of[1]) != "sh" {
			return "", fmt.Errorf("Omarchy runs scripts with Bash, and this one is for %s", of[1])
		}
		at := h.Home(hookFolder + "/" + event + ".d/" + name)
		if h.Exists(at) || h.Exists(at+asleep) {
			return "", fmt.Errorf("a script called %s already exists for this event", name)
		}
		return file, nil
	}
}

func setHook(h *Host, a Args) (string, error) {
	hook, err := findHook(h, a.Text("path"))
	if err != nil || hook.Flag("on") == a.Flag("on") {
		return "", err
	}
	from, to := hookFile(h, hook.Text("path"), hook.Flag("on")), hookFile(h, hook.Text("path"), a.Flag("on"))
	if h.Exists(to) {
		return "", fmt.Errorf("a script called %s already exists", path.Base(to))
	}
	return "", h.Rename(from, to)
}
