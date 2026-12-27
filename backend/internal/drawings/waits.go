package drawings

// Waits is whether a drawing is still being read as a whole. Those that aren't named here say it of each of their parts.
func Waits(of any) bool {
	switch of := of.(type) {
	case Gallery:
		return of.Reading
	case Swatches:
		return of.Reading
	case Screen:
		return of.Reading
	case Ground:
		return of.Reading
	}
	return false
}
