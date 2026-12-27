package metric

import (
	"slices"
	"sync"
)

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
				value, ok := written.Load(m.Name)
				switch {
				case !ok || err != nil:
				case m.Folder:
					s.values = h.whereabouts(value.(string))
				default:
					s.values = Values{"": value}
				}
				return s, err
			}
		}
	}
	return all
}
