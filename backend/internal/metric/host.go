package metric

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/user"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"
)

// askWithin is how long a command or service may take to answer.
const askWithin = 1500 * time.Millisecond

// Host is the machine as one round of callbacks sees it. A file, command or service is asked once
// per round however many metrics use it, so they all describe the same moment.
//
// Under a root other than "", which is for tests, nothing real is reached: commands answer from
// commands/ and services from dbus/ inside it.
type Host struct {
	Now    time.Time
	root   string
	bus    *bus
	engine *Engine
	// restoring is that an action undoes a change, or makes one again.
	restoring bool
	// former is that of the Step that it does.
	former string
	// missed is what an action couldn't change: see Miss.
	missed misses
	// would is what it only says that it would change: see WouldChange.
	would []string
	// until ends the commands of a duty with it. nil is never.
	until context.Context

	mu      sync.Mutex
	answers map[string]*answer
}

type answer struct {
	once  sync.Once
	value any
	err   error
}

// NewHost starts a round. Paths are read under root.
func NewHost(root string, now time.Time) *Host {
	if root != "" {
		if abs, err := filepath.Abs(root); err == nil {
			root = abs
		}
	}
	return &Host{Now: now, root: root, answers: map[string]*answer{}}
}

func ask[T any](h *Host, question string, find func() (T, error)) (T, error) {
	h.mu.Lock()
	a := h.answers[question]
	if a == nil {
		a = &answer{}
		h.answers[question] = a
	}
	h.mu.Unlock()
	a.once.Do(func() { a.value, a.err = find() })
	v, _ := a.value.(T)
	return v, a.err
}

// File returns the contents of an absolute path. Callbacks share it, so they must not change it.
func (h *Host) File(path string) ([]byte, error) {
	return ask(h, "file "+path, func() ([]byte, error) { return readFile(filepath.Join("/", h.root, path)) })
}

// readFile is os.ReadFile for a path that somebody may have typed: a device or a pipe may never end, or never begin.
func readFile(path string) ([]byte, error) {
	switch info, err := os.Stat(path); {
	case err != nil:
		return nil, err
	case !info.Mode().IsRegular() && !info.IsDir():
		return nil, &fs.PathError{Op: "read", Path: path, Err: errors.New("it isn't a file")}
	}
	return os.ReadFile(path)
}

// Command returns what a program prints.
func (h *Host) Command(name string, args ...string) (string, error) {
	return h.Slow(askWithin, name, args...)
}

// Slow is Command for a program that may take longer. Its metric needs a Within too.
func (h *Host) Slow(within time.Duration, name string, args ...string) (string, error) {
	line := strings.Join(append([]string{name}, args...), " ")
	return ask(h, "command "+line, func() (string, error) {
		if h.root != "" {
			out, err := os.ReadFile(filepath.Join("/", h.root, "commands", strings.ReplaceAll(line, "/", "_")))
			return string(out), err
		}
		return h.run(Do{Name: name, Args: args, Within: within})
	})
}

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

// Collecting is whether atmosd reads in the background for its history.
func (h *Host) Collecting() (bool, error) {
	if h.engine == nil {
		return false, Absent("history isn't available")
	}
	return h.engine.store.Collecting()
}

// Collect turns that on or off.
func (h *Host) Collect(on bool) error {
	if h.engine == nil {
		return Absent("history isn't available")
	}
	return h.engine.Collect(on)
}

func (h *Host) fixture(s Service) (Objects, error) {
	data, err := os.ReadFile(filepath.Join("/", h.root, "dbus", string(s)+".json"))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, s.stopped()
	}
	if err != nil {
		return nil, err
	}
	var out Objects
	err = json.Unmarshal(data, &out)
	return out, err
}

// Absent is the error for something this machine doesn't have. It is reported as unavailable,
// not as a failure.
func Absent(why string) error { return &absent{why: why} }

// Lacks is Absent for a thing by its name, such as "battery", for who has to know what it is that isn't there.
func Lacks(thing string) error { return &absent{why: "no " + thing, lacks: thing} }

// Mendable is Absent for a thing that isn't ready, with what makes it so.
func Mendable(thing, why string, by *Step) error { return &absent{why, thing, by} }

type absent struct {
	why, lacks string
	mend       *Step
}

func (a *absent) Error() string { return a.why }

// Fresh is the same machine a moment later: what was asked before is asked again.
func (h *Host) Fresh() *Host {
	return &Host{
		Now: time.Now(), root: h.root, bus: h.bus, engine: h.engine, restoring: h.restoring, former: h.former, until: h.until,
		answers: map[string]*answer{},
	}
}

// Clock is the time, which stands still on a made-up machine.
func (h *Host) Clock() time.Time {
	if h.Pretending() {
		return h.Now
	}
	return time.Now()
}

// Later is the same machine once this much time has gone by. On a made-up one nothing happens meanwhile.
func (h *Host) Later(after time.Duration) *Host {
	if h.Pretending() {
		return h
	}
	time.Sleep(after)
	return h.Fresh()
}

// User is whose session this is. Of the one of a made-up machine only the number is known.
func (h *Host) User() user.User {
	if h.Pretending() {
		return user.User{Uid: "1000"}
	}
	if u, err := user.Current(); err == nil {
		return *u
	}
	return user.User{Uid: strconv.Itoa(os.Getuid())}
}

// Check is what became of something, for programs that don't tell whether it has worked. A made-up machine does nothing
// by itself, so there it always has.
func (h *Host) Check(worked func(*Host) error) error {
	if h.Pretending() {
		return nil
	}
	return worked(h.Fresh())
}

// Await is Check for what may take a moment, and says whether it was so within that time.
func (h *Host) Await(within time.Duration, so func(*Host) bool) bool {
	return h.Pretending() || Until(within, func() bool { return so(h.Fresh()) })
}

// Until looks again and again until something is so, for as long as that may take, and says whether it is.
func Until(within time.Duration, so func() bool) bool {
	deadline := time.Now().Add(within)
	for pause := 10 * time.Millisecond; !so(); pause = min(2*pause, 150*time.Millisecond) {
		if time.Now().Add(pause).After(deadline) {
			return false
		}
		time.Sleep(pause)
	}
	return true
}

// Lasting is the same machine for what a duty still has to do when it ends.
func (h *Host) Lasting() *Host {
	out := h.Fresh()
	out.until = nil
	return out
}

// Restoring is whether an action undoes a change, or makes one again. What it is given was there before, and may
// be something that isn't offered any more.
func (h *Host) Restoring() bool { return h.restoring }

// Former is what the action left in its Step for this, or "".
func (h *Host) Former() string { return h.former }

// Pretending is whether this is a test root, where commands don't run and nothing reacts.
func (h *Host) Pretending() bool { return h.root != "" }
