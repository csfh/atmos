package metric

import (
	"os"
	"slices"
	"sync"
)

// What tests need, of other packages as well.

// Obliging are the metrics of a made-up machine that goes along with what it is told. Its commands do nothing, so a
// setting is read as what was written last. All that follows a change can be tried with it for every setting.
func Obliging(all []Metric) []Metric {
	all = slices.Clone(all)
	var written sync.Map
	for i, m := range all {
		if m.Write == nil {
			continue
		}
		all[i].Write = func(h *Host, value any) error {
			err := m.Write(h, value)
			if err == nil {
				written.Store(m.Name, value)
			}
			return err
		}
		all[i].Read.start = func() sampler {
			read := m.Read.start()
			return func(h *Host) (sample, error) {
				s, err := read(h)
				if value, ok := written.Load(m.Name); ok && err == nil {
					s.values = Values{"": value}
				}
				return s, err
			}
		}
	}
	return all
}

// OnlyPrograms has the session know nothing but the home folder and the programs in these folders, separated as in PATH,
// until a test calls what it returns. Otherwise a test could run those of the machine that it runs on, and switch off
// somebody's network.
func OnlyPrograms(path string) (restore func()) {
	session.mu.Lock()
	defer session.mu.Unlock()
	before := session.made
	session.made = []string{"PATH=" + path, "HOME=" + os.Getenv("HOME")}
	return func() {
		session.mu.Lock()
		defer session.mu.Unlock()
		session.made = before
	}
}
