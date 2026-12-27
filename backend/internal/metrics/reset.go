package metrics

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// A reset takes back what Atmos has changed. Each setting is put back to what it was before, unless somebody else has
// changed it since. Then the files go that Atmos wrote, and what it wrote into the user's own, after a copy was made.
func init() {
	Offer(Action{Name: "atmos.reset", Run: func(h *Host, _ Args) (string, error) {
		plan, err := planReset(h)
		if err != nil {
			return "", err
		}
		return plan.run(h)
	}})
}

// run does all that it can, and says what is left.
func (r reset) run(h *Host) (string, error) {
	if len(r.rows()) == 0 {
		return "There is nothing to reset.", nil
	}
	folder, err := r.backUp(h)
	if err != nil {
		return "", err
	}
	var failed missed
	back := r.putBack(h, &failed)
	r.clearFiles(h, &failed)
	if !r.clearRoot(h, &failed) {
		r.rooted = nil // which covers then doesn't
	}
	_ = h.Run("hyprctl", "reload")
	h.Over(func(name, of string) bool {
		return back[[2]string{name, of}] || isLine(name) || r.covers(Left{Row: Row{"name": name}})
	})
	if len(failed) > 0 {
		return "", errors.New("the rest is done, but this was not:\n" + strings.Join(failed, "\n"))
	}
	said := "Everything that Atmos changed is as it was before."
	if folder != "" {
		said += " A copy of the files is in " + strings.Replace(folder, h.Home(""), "~", 1) + "."
	}
	return said, nil
}

// missed is what couldn't be done, and why.
type missed []string

func (m *missed) note(what string, err error) {
	if err != nil {
		*m = append(*m, what+": "+Why(err))
	}
}

// putBack gives settings and things the value that they had, and says of which it did.
func (r reset) putBack(h *Host, missed *missed) map[[2]string]bool {
	back := map[[2]string]bool{}
	for _, left := range r.left {
		name, of := thing(left)
		err := left.Why
		if err == nil {
			err = h.PutBack(left)
		}
		missed.note(strings.TrimSpace(name+" "+of), err)
		back[[2]string{name, of}] = err == nil
	}
	return back
}

// clearFiles takes away what is in the user's files.
func (r reset) clearFiles(h *Host, missed *missed) {
	if slices.ContainsFunc(r.files, func(f fileChange) bool { return strings.HasSuffix(f.path, "/"+reminder+".timer") }) {
		_ = h.Run("systemctl", "--user", "disable", "--now", reminder+".timer")
	}
	// Putting things back has changed some of the files.
	files, err := resetFiles(h.Fresh())
	missed.note("the files", err)
	for _, f := range files {
		missed.note(f.path, h.Edit(f.path, func(string) (string, error) { return f.text, nil }))
	}
	for _, path := range r.locks {
		missed.note(path, os.Remove(h.Path(path)))
	}
	for _, folder := range []string{profileFolder, ".config/atmos"} {
		_ = os.Remove(h.Path(h.Home(folder))) // only when it is empty
	}
}

// clearRoot takes away what only the administrator can, and says whether it did.
func (r reset) clearRoot(h *Host, missed *missed) bool {
	if len(r.rooted) == 0 {
		return true
	}
	var paths []string
	for _, f := range r.rooted {
		paths = append(paths, f.path)
	}
	err := asRoot(h, undoAll(r.rooted), "", paths...)
	missed.note(strings.Join(paths, " and "), err)
	return err == nil
}

// undoAll is a script that gets the paths of the files. All of it is tried, whatever fails.
func undoAll(files []rootFile) string {
	var script strings.Builder
	script.WriteString("failed=0; ")
	for _, f := range files {
		script.WriteString("{ " + f.undo + "; } || failed=1; shift; ")
	}
	return script.String() + "exit $failed"
}

// backUp copies the files that are about to change to a new folder, laid out as in the home directory.
func (r reset) backUp(h *Host) (string, error) {
	if len(r.files) == 0 {
		return "", nil
	}
	folder := h.Home(fmt.Sprintf(".local/state/atmos/before-reset-%d", h.Now.UnixMilli()))
	// There may be passwords in them.
	if err := os.MkdirAll(h.Path(folder), 0o700); err != nil {
		return "", err
	}
	for _, f := range r.files {
		at := filepath.Join(folder, filepath.Dir(strings.TrimPrefix(f.path, h.Home(""))))
		if _, err := h.CopyInto(at, f.path); err != nil {
			return "", err
		}
	}
	return folder, nil
}
