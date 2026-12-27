package metric

import "time"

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
