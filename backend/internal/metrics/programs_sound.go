package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// programSound is when programs start or stop to play, or are made louder.
var programSound = Told(polled, func(line string) bool {
	return strings.Contains(line, " on sink-input #") || strings.Contains(line, " on server #")
}, "pactl", "subscribe")

// recordings is when programs start or stop to record.
var recordings = Told(polled, func(line string) bool {
	return strings.Contains(line, " on source-output #") || strings.Contains(line, " on server #")
}, "pactl", "subscribe")

func init() {
	Register(Text{Name: "audio.microphone_use", On: recordings, Keep: NoHistory, Read: usesMicrophone})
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

// playedBy is all that a program plays, which is something.
func playedBy(h *Host, program string) ([]soundStream, error) {
	playing, err := soundStreams(h)
	if err != nil {
		return nil, err
	}
	playing = slices.DeleteFunc(playing, func(s soundStream) bool { return s.program() != program })
	if len(playing) == 0 {
		return nil, fmt.Errorf("%s isn't playing sound any more", program)
	}
	return playing, nil
}

// usesMicrophone names the programs that record from a microphone.
func usesMicrophone(h *Host) (string, error) {
	var sources []audioNode
	if err := askJSON(h, &sources, "pactl", "-f", "json", "list", "sources"); err != nil {
		return "", err
	}
	// What records the speakers hears nobody.
	microphones := map[int]bool{}
	for _, source := range sources {
		if source.MonitorOf == "" {
			microphones[source.Index] = true
		}
	}
	if len(microphones) == 0 {
		return "", noSound[microphone]
	}
	var streams []soundStream
	if err := askJSON(h, &streams, "pactl", "-f", "json", "list", "source-outputs"); err != nil {
		return "", err
	}
	var names []string
	for _, s := range streams {
		name := s.program()
		// Atmos records with one of these itself, for a test, and a mixer only measures how loud it is.
		ours := name == "pw-record" || name == "pw-cat"
		if name != "" && !ours && !s.Corked && microphones[s.Source] && s.Properties["media.name"] != "Peak detect" {
			names = append(names, name)
		}
	}
	slices.Sort(names)
	return cmp.Or(strings.Join(slices.Compact(names), ", "), "None"), nil
}

// soundStream is one thing that a program plays or records. A browser has one for each tab with sound.
type soundStream struct {
	Index  int  `json:"index"`
	Source int  `json:"source"`
	Corked bool `json:"corked"`
	Mute   bool `json:"mute"`
	Volume map[string]struct {
		Percent string `json:"value_percent"`
	} `json:"volume"`
	Properties map[string]string `json:"properties"`
}

// throughALSA is how a program is called that knows neither PipeWire nor PulseAudio.
var throughALSA = regexp.MustCompile(`^(?:ALSA plug-in|PipeWire ALSA) \[(.+)\]$`)

func (s soundStream) program() string {
	for _, from := range []string{"application.name", "node.name", "application.process.binary", "media.name"} {
		if name := strings.TrimSpace(s.Properties[from]); name != "" {
			if inner := throughALSA.FindStringSubmatch(name); inner != nil {
				return inner[1]
			}
			return name
		}
	}
	return ""
}

// sound is that of its loudest side.
func (s soundStream) sound() sound {
	is := sound{Muted: s.Mute}
	for _, side := range s.Volume {
		v, _ := strconv.ParseFloat(strings.TrimSpace(strings.TrimSuffix(side.Percent, "%")), 64)
		is.Volume = max(is.Volume, v)
	}
	return is
}

// soundStreams leaves out what is over before anyone could turn it down, such as the sound of a notification or
// the one that tests the speakers, and what only holds a place, as the one that reads text aloud does all day.
func soundStreams(h *Host) ([]soundStream, error) {
	var all, out []soundStream
	if err := askJSON(h, &all, "pactl", "-f", "json", "list", "sink-inputs"); err != nil {
		return nil, err
	}
	for _, s := range all {
		switch name := s.program(); {
		case name == "", name == "pw-play", name == "pw-cat", strings.HasPrefix(name, "speech-dispatcher"),
			strings.EqualFold(s.Properties["media.role"], "event"):
		default:
			out = append(out, s)
		}
	}
	return out, nil
}
