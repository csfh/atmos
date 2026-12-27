package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// programSound is when programs start or stop to play, or are made louder.
var programSound = Told(polled, func(line string) bool {
	return strings.Contains(line, " on sink-input #") || strings.Contains(line, " on server #")
}, "pactl", "subscribe")

func init() {
	Register(Table{
		Name: "audio.programs", On: programSound, Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("volume", Percent), FlagColumn("muted"), TextColumn("icon")},
		Read:    playingPrograms,
		Within:  previewing + previewWithin,
	})
	Offer(Action{
		Name:  "audio.set_program_volume",
		Takes: []Column{TextColumn("program"), NumberColumn("volume", Percent)}, Table: "audio.programs",
		Changes: func(h *Host, a Args) (Effect, error) {
			playing, err := playedBy(h, a.Text("program"))
			was, to := math.Round(soundOf(playing).Volume), math.Round(a.Number("volume"))
			does := Effect{
				Of: a.Text("program"), Was: fmt.Sprintf("%.0f%%", was), Now: fmt.Sprintf("%.0f%%", to),
				Undo: soundBack("audio.set_program_volume", a.With("volume", min(was, 100)), playing),
			}
			if was == to && !alike(playing, func(s sound) float64 { return math.Round(s.Volume) }) {
				does.Was = "" // only what was quieter changes
			}
			return does, err
		},
		Run: func(h *Host, a Args) (string, error) {
			to := math.Round(a.Number("volume"))
			if to < 0 || to > 100 {
				return "", errors.New("volume must be from 0% to 100%")
			}
			return "", setSound(h, a, func(now sound, was *sound) sound {
				if was != nil {
					return sound{was.Volume, was.Muted || now.Muted} // one that was muted since stays so
				}
				return sound{to, now.Muted && to == 0} // whoever turns it up wants to hear it
			})
		},
	})
	Offer(Action{
		Name:  "audio.mute_program",
		Takes: []Column{TextColumn("program"), FlagColumn("on")}, Table: "audio.programs",
		Changes: func(h *Host, a Args) (Effect, error) {
			playing, err := playedBy(h, a.Text("program"))
			known := alike(playing, func(s sound) bool { return s.Muted })
			does := turned("audio.mute_program", a.Text("program"), soundOf(playing).Muted, known, a)
			if does.Undo != nil {
				does.Undo = soundBack(does.Undo.Name, does.Undo.With, playing)
			}
			return does, err
		},
		Run: func(h *Host, a Args) (string, error) {
			return "", setSound(h, a, func(now sound, was *sound) sound {
				if was != nil {
					return sound{now.Volume, was.Muted}
				}
				return sound{now.Volume, a.Flag("on")}
			})
		},
	})
}

// playingPrograms are those that play something now.
func playingPrograms(h *Host) ([]Row, error) {
	playing, err := soundStreams(h)
	if err != nil {
		return nil, err
	}
	rows := []Row{}
	if len(playing) == 0 {
		return rows, nil
	}
	icons, streams := map[string]string{}, map[string][]soundStream{}
	looks, drawn := programLooks(h), newIcons(h)
	for _, s := range playing {
		name := s.program()
		streams[name] = append(streams[name], s)
		if icons[name] == "" {
			says := s.Properties["application.icon_name"]
			app := looks(s.Properties["application.process.binary"], says, name)
			icons[name] = cmp.Or(app.icon, drawn.of(cmp.Or(says, launcherIcon(h, s.Properties["application.process.id"]))))
		}
	}
	for name, all := range streams {
		is := soundOf(all)
		rows = append(rows, Row{"name": name, "volume": is.Volume, "muted": is.Muted, "icon": icons[name]})
	}
	sortRows(rows, "name")
	return rows, nil
}

// sound is how loud something plays, or would if it weren't muted.
type sound struct {
	Volume float64 `json:"volume"`
	Muted  bool    `json:"muted"`
}

// soundOf is how a program sounds: like the loudest that it plays, of what can be heard if there is any.
func soundOf(playing []soundStream) sound {
	is := sound{Muted: true}
	for _, s := range playing {
		switch {
		case is.Muted && !s.Mute:
			is = s.sound()
		case is.Muted == s.Mute:
			is.Volume = max(is.Volume, s.sound().Volume)
		}
	}
	return is
}

// alike is whether all that a program plays is the same in this.
func alike[T comparable](playing []soundStream, in func(sound) T) bool {
	return !slices.ContainsFunc(playing, func(s soundStream) bool { return in(s.sound()) != in(playing[0].sound()) })
}

// soundBack takes back an action that sets all that a program plays to the same. Each of it, by its number, gets the
// sound that it had, and what plays only since then what the step says.
func soundBack(action string, with Args, playing []soundStream) *Step {
	each := map[int]sound{}
	for _, s := range playing {
		each[s.Index] = s.sound()
	}
	text, _ := json.Marshal(each) // numbers and flags always can be
	back := Back(action, with)
	back.Former = string(text)
	return back
}

// setSound changes how all that a program plays sounds. was is how it did before the change that this undoes, or nil.
func setSound(h *Host, a Args, to func(now sound, was *sound) sound) error {
	playing, err := playedBy(h, a.Text("program"))
	if err != nil {
		return err
	}
	each := map[int]*sound{}
	if text := h.Former(); text != "" {
		if err := json.Unmarshal([]byte(text), &each); err != nil {
			return err
		}
	}
	for _, s := range playing {
		now, id := s.sound(), strconv.Itoa(s.Index)
		want := to(now, each[s.Index])
		if want.Volume != now.Volume {
			if err := h.Run("pactl", "set-sink-input-volume", id, fmt.Sprintf("%.0f%%", want.Volume)); err != nil {
				return err
			}
		}
		if want.Muted != now.Muted {
			if err := h.Run("pactl", "set-sink-input-mute", id, either(want.Muted, "1", "0")); err != nil {
				return err
			}
		}
	}
	return nil
}
