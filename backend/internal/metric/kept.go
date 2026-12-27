package metric

import (
	"fmt"
	"os"
	"strings"
	"sync"
	"syscall"
	"time"
)

// still is how long the answer of a program is kept while what is behind it is the same: it could have
// something else behind it, too.
const still = time.Minute

// kept are answers of programs, and the sign that each was given for.
type kept struct {
	mu   sync.Mutex
	said map[string]said
}

type said struct {
	words string
	err   error
	at    time.Time
	sign  string
}

func (k *kept) forget() {
	k.mu.Lock()
	defer k.mu.Unlock()
	clear(k.said)
}

// CommandOf is Command for a program that only says what is in a file. It isn't started again as long as the
// file is the same: that is cheap to see, and starting it every other second isn't.
func (h *Host) CommandOf(file, name string, args ...string) (string, error) {
	// Looked at first, or a change while it runs would go unnoticed.
	return h.CommandWhile(h.SignOf(file), name, args...)
}

// SignOf is the sign for CommandWhile of a program that these files are behind. It is another one whenever something
// else is in one of them, or in a folder whose files are only replaced. Of several, one that isn't there is a sign
// as well, and of a single one there is none.
func (h *Host) SignOf(files ...string) string {
	signs := make([]string, len(files))
	for i, file := range files {
		info, err := os.Stat(h.Path(file))
		if err != nil {
			continue
		}
		signs[i] = fmt.Sprint(info.Size(), info.ModTime().UnixNano())
		if stat, ok := info.Sys().(*syscall.Stat_t); ok {
			signs[i] += fmt.Sprint(" ", stat.Dev, stat.Ino)
		}
	}
	return strings.Join(signs, "|")
}

// CommandWhile is Command for a program whose answer can only be another when the sign is. "" is no sign, and
// then it is asked every time.
func (h *Host) CommandWhile(sign, name string, args ...string) (string, error) {
	return h.while(sign, func(err error) bool { return err == nil }, name, args...)
}

// AgreesWhile is whether a program that answers with its exit status says yes. A no is kept like a yes, while
// the sign is the same. That it couldn't be asked is no answer, and isn't.
func (h *Host) AgreesWhile(sign, name string, args ...string) bool {
	answered := func(err error) bool { return err == nil || Refused(err) }
	_, err := h.while(sign, answered, name, args...)
	return err == nil
}

func (h *Host) while(sign string, keep func(error) bool, name string, args ...string) (string, error) {
	if sign == "" || h.engine == nil || h.Pretending() {
		return h.Command(name, args...)
	}
	k, line := &h.engine.kept, strings.Join(append([]string{name}, args...), " ")
	k.mu.Lock()
	last, ok := k.said[line]
	k.mu.Unlock()
	if age := h.Now.Sub(last.at); ok && last.sign == sign && age >= 0 && age < still {
		return last.words, last.err
	}
	words, err := h.Command(name, args...)
	if !keep(err) {
		return words, err
	}
	k.mu.Lock()
	defer k.mu.Unlock()
	if k.said == nil {
		k.said = map[string]said{}
	}
	k.said[line] = said{words: words, err: err, at: h.Now, sign: sign}
	return words, err
}
