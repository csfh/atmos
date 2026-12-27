package metric

import (
	"bufio"
	"os/exec"
	"time"
)

// teller tells of changes: a program that prints a line whenever something changes, or the kernel, of files.
type teller struct {
	every time.Duration
	about func(line string) bool
	name  string
	args  []string
	files []string
	// partly is that it tells of some changes only, so that the clock goes on.
	partly bool
}

// Told reads again when a program, which goes on until it is stopped, prints a line that is about it. The
// program runs only while somebody watches. Until it does, and wherever it can't, this is Every.
func Told(every time.Duration, about func(line string) bool, name string, args ...string) Source {
	return &teller{every: every, about: about, name: name, args: args}
}

func (*teller) source() {}

const (
	// trust is how long somebody has to watch before a teller is started, and how long that has to run
	// before it is relied on: by then it listens.
	trust = time.Second
	// untold is how often to read what a teller says nothing about, in case it should have.
	untold = 30 * time.Second
)

// ear is what listens to a teller.
type ear struct {
	// next is when to start it, and on is whether it has been.
	next time.Time
	on   bool
	// since is when it began to run, which is never while it doesn't.
	since time.Time
	stop  func()
	ended bool
}

func (a *ear) end() {
	a.ended = true
	if a.stop != nil {
		a.stop()
	}
}

// listen starts the tellers of what is watched, stops the others, and returns how long until the next is
// to start. mu is held.
func (e *Engine) listen(now time.Time) time.Duration {
	wait := time.Hour
	if e.root != "" {
		return wait
	}
	wanted := map[*teller]bool{}
	for _, s := range e.slots {
		if t, ok := s.metric.When.(*teller); ok {
			wanted[t] = true
		}
	}
	for t, a := range e.ears {
		if !wanted[t] {
			a.end()
			delete(e.ears, t)
		}
	}
	for t := range wanted {
		a := e.ears[t]
		if a == nil {
			a = &ear{next: now.Add(e.trust)}
			e.ears[t] = a
		}
		if a.on {
			continue
		}
		if left := a.next.Sub(now); left > 0 {
			wait = min(wait, left)
			continue
		}
		a.on = true
		go e.hear(t, a)
	}
	return wait
}

// hears is whether any change of what source tells of would be heard. mu is held.
func (e *Engine) hears(source Source, now time.Time) bool {
	t, ok := source.(*teller)
	if !ok || t.partly || e.ears[t] == nil {
		return false
	}
	since := e.ears[t].since
	return !since.IsZero() && now.Sub(since) >= e.trust
}

// began is that a listens from now on, until stop is called.
func (e *Engine) began(a *ear, stop func()) {
	e.mu.Lock()
	defer e.mu.Unlock()
	a.since, a.stop = time.Now(), stop
	if a.ended {
		stop()
	}
}

// hear passes on what a teller says, until it ends.
func (e *Engine) hear(t *teller, a *ear) {
	if t.files != nil {
		e.touches(t, a)
	} else {
		e.lines(t, a)
	}
	e.mu.Lock()
	a.on, a.since, a.stop = false, time.Time{}, nil
	a.next = time.Now().Add(untold)
	e.mu.Unlock()
	// Back to the clock.
	e.changed(t)
}

// lines passes on what a program prints.
func (e *Engine) lines(t *teller, a *ear) {
	file, err := program(t.name)
	if err != nil {
		return
	}
	cmd := exec.Command(file, t.args...)
	cmd.Env, cmd.Dir = session.environment(), "/"
	out, err := cmd.StdoutPipe()
	if err != nil || cmd.Start() != nil {
		return
	}
	e.began(a, func() { _ = cmd.Process.Kill() })
	for lines := bufio.NewScanner(out); lines.Scan(); {
		if t.about(lines.Text()) {
			e.changed(t)
		}
	}
	_ = cmd.Process.Kill()
	_ = cmd.Wait()
}

// deafen stops all tellers.
func (e *Engine) deafen() {
	e.mu.Lock()
	defer e.mu.Unlock()
	for t, a := range e.ears {
		a.end()
		delete(e.ears, t)
	}
}
