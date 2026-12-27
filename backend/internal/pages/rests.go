package pages

import "github.com/csfh/atmos/backend/internal/machine"

// rests is whether a level has no effect as others are now, though it can be set for later, and why that is for who
// can't see that its slider is gray, where its row doesn't say so.
func rests(m machine.Machine, setting string) (so bool, why string) {
	muted := map[string]string{"audio.volume": "audio.muted", "audio.microphone_volume": "audio.microphone_muted"}
	if by := muted[setting]; by != "" && m.On(by) {
		return true, "Muted."
	}
	return moot(m, setting) != "", ""
}
