package metric

import (
	"fmt"
	"strings"
)

// play does steps that were done before. It fails when none of them can be, and else tells which couldn't. The caller
// holds the locks of what they change.
func (e *Engine) play(steps []Step) (Done, error) {
	var done Done
	var said []string
	var last error
	failed := 0
	for _, s := range steps {
		did, err := e.step(s)
		if err != nil {
			done.Missed.add(s.Name, err)
			last = err
			failed++
			continue
		}
		done.Missed = append(done.Missed, did.Missed...)
		if did.Said != "" {
			said = append(said, did.Said)
		}
	}
	if failed > 0 && failed == len(steps) {
		return Done{}, last
	}
	done.Said = strings.Join(said, " ")
	return done, nil
}

// changing are the locks of what steps change.
func changing(steps []Step) []string {
	names := make([]string, len(steps))
	for i, s := range steps {
		names[i] = s.Name
		if a, ok := actions[s.Name]; ok {
			names[i] = a.queue()
		}
	}
	return names
}

// step does one, without a note of it. It leads to what was there before, so a setting isn't held to its limits. The
// caller holds its lock.
func (e *Engine) step(s Step) (Done, error) {
	if m, ok := e.metrics[s.Name]; ok {
		if err := m.writes(s.Value); err != nil {
			return Done{}, err
		}
		_, err := e.write(m, s.Value)
		return Done{}, err
	}
	a, ok := actions[s.Name]
	if !ok {
		return Done{}, fmt.Errorf("this version of Atmos has no %s", s.Name)
	}
	args, err := a.accept(s.With)
	if err != nil {
		return Done{}, err
	}
	return e.run(a, args, &s)
}
