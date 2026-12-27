package metric

// journalLimit is how many changes are remembered, besides the first and the last of each thing.
const journalLimit = 500

// prune forgets the oldest. What a thing was at first, and was made last, stays for as long as there is a change
// of it, so that everything can be put back.
func (j *journal) prune() {
	if len(j.all) <= journalLimit {
		return
	}
	last := map[string]*made{}
	for _, c := range j.all {
		for _, thing := range c.things() {
			last[thing] = c
		}
	}
	first, old := map[string]bool{}, len(j.all)-journalLimit
	var kept []*made
	for i, c := range j.all {
		keep := i >= old || c.Until != 0
		for _, thing := range c.things() {
			keep = keep || !first[thing] || last[thing] == c
			first[thing] = true
		}
		if keep {
			kept = append(kept, c)
		} else {
			j.store.forget(c.id)
		}
	}
	j.all = kept
}
