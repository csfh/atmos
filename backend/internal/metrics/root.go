package metrics

import (
	"errors"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// A file that is all of Atmos's begins with one of these. The first is for one that has nothing to do with resetting.
const (
	byAtmos   = "# Written by Atmos."
	removable = byAtmos + " `atmos reset` removes it."
)

// writeFile is how a script begins that writes its input to a file, which everybody may read.
const writeFile = `mkdir -p "${1%/*}" && cat > "$1" && chmod 644 "$1"`

// asRoot runs a script as root, all of it as one command, so that one password is enough. Its text is always the
// same: what it is about are its arguments, and the text of a file is its input.
func asRoot(h *Host, script, input string, args ...string) error {
	_, err := h.Do(Do{Name: "sh", Args: append([]string{"-c", "PATH=/usr/bin:/usr/sbin; " + script, "sh"}, args...), Input: input, Admin: true})
	return unnamed(err, "sh")
}

// unnamed leaves out the program that said it, where that is only our way to do something.
func unnamed(err error, program string) error {
	if err == nil {
		return nil
	}
	if said, ok := strings.CutPrefix(err.Error(), program+": "); ok {
		return errors.New(said)
	}
	return err
}
