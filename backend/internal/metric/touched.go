package metric

import (
	"encoding/binary"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"time"
)

// Files reads again when one of files changes, appears or goes, as the kernel tells. They are in the user's
// home directory, and one that ends in a slash is a folder, for all that is in it. As with Told, this is
// Every until it listens, and wherever it can't.
func Files(every time.Duration, files ...string) Source {
	return &teller{every: every, files: files}
}

// EveryAnd reads on a beat, and also at once when one of files changes. It is for what files tell of only in
// part.
func EveryAnd(d time.Duration, files ...string) Source {
	return &teller{every: d, files: files, partly: true}
}

const touched = syscall.IN_CLOSE_WRITE | syscall.IN_CREATE | syscall.IN_DELETE | syscall.IN_MOVED_FROM | syscall.IN_MOVED_TO

// watched is which names matter in each folder that is watched, by the number the kernel gives it. The empty
// name is all of them.
type watched map[int32]map[string]bool

// add watches for file, and for its folder, which may be put in the place of another.
func (w watched) add(fd int, file string) {
	in := func(folder, name string) bool {
		n, err := syscall.InotifyAddWatch(fd, folder, touched|syscall.IN_ONLYDIR)
		if err != nil {
			return false
		}
		id := int32(n)
		if w[id] == nil {
			w[id] = map[string]bool{}
		}
		w[id][name] = true
		return true
	}
	if strings.HasSuffix(file, "/") {
		in(file, "")
	}
	at := filepath.Clean(file)
	// Up to a folder that is there.
	for level := 1; at != "/" && at != "."; level++ {
		folder := filepath.Dir(at)
		if there := in(folder, filepath.Base(at)); there && level > 1 {
			return
		}
		at = folder
	}
}

func (w watched) addAll(fd int, files []string) {
	for _, file := range files {
		w.add(fd, file)
		// Also where it is linked to, as from a folder of dotfiles.
		if target, err := filepath.EvalSymlinks(file); err == nil && target != filepath.Clean(file) {
			if strings.HasSuffix(file, "/") {
				target += "/"
			}
			w.add(fd, target)
		}
	}
}

// about is whether any of the events, as the kernel writes them, is about what is watched.
func (w watched) about(events []byte) bool {
	const head = syscall.SizeofInotifyEvent
	found := false
	for len(events) >= head {
		id := int32(binary.NativeEndian.Uint32(events))
		mask := binary.NativeEndian.Uint32(events[4:])
		end := head + int(binary.NativeEndian.Uint32(events[12:]))
		if end > len(events) {
			break
		}
		name := strings.TrimRight(string(events[head:end]), "\x00")
		// Some were lost, or a folder is gone.
		if mask&(syscall.IN_Q_OVERFLOW|syscall.IN_IGNORED) != 0 || w[id][""] || w[id][name] {
			found = true
		}
		events = events[end:]
	}
	return found
}

// touches passes on that files change, until it is ended.
func (e *Engine) touches(t *teller, a *ear) {
	fd, err := syscall.InotifyInit1(syscall.IN_CLOEXEC | syscall.IN_NONBLOCK)
	if err != nil {
		return
	}
	events := os.NewFile(uintptr(fd), "inotify")
	defer events.Close()
	raw, err := events.SyscallConn()
	if err != nil {
		return
	}
	h := e.host(time.Now())
	files := make([]string, len(t.files))
	for i, file := range t.files {
		files[i] = h.Home(file)
		if strings.HasSuffix(file, "/") {
			files[i] += "/"
		}
	}
	all := watched{}
	watch := func() { _ = raw.Control(func(fd uintptr) { all.addAll(int(fd), files) }) }
	watch()
	e.began(a, func() { events.Close() })
	buffer := make([]byte, 16<<10)
	for {
		n, err := events.Read(buffer)
		if err != nil {
			return
		}
		if all.about(buffer[:n]) {
			// First, or a change to what is new would go unheard.
			watch()
			e.changed(t)
		}
	}
}
