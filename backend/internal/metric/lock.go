package metric

import (
	"slices"
	"sync"
)

// keyed gives everything with the same name the same lock.
type keyed struct{ locks sync.Map }

// lock takes the locks of these names, always in the same order, so that two who want several can't wait for each other.
func (k *keyed) lock(names ...string) (unlock func()) {
	names = slices.Compact(slices.Sorted(slices.Values(names)))
	for _, name := range names {
		l, _ := k.locks.LoadOrStore(name, &sync.Mutex{})
		l.(*sync.Mutex).Lock()
	}
	return func() {
		for _, name := range names {
			l, _ := k.locks.Load(name)
			l.(*sync.Mutex).Unlock()
		}
	}
}
