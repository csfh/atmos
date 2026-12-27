package arrange

// reached are those that can be reached from the first, and the others.
func reached(all []Screen) (found, rest []Screen) {
	first := min(1, len(all))
	found, rest = append(found, all[:first]...), all[first:]
	for i := 0; i < len(found); i++ {
		var far []Screen
		for _, s := range rest {
			if s.touches(found[i]) {
				found = append(found, s)
			} else {
				far = append(far, s)
			}
		}
		rest = far
	}
	return found, rest
}
