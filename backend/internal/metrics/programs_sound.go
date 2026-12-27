package metrics

import (
	"cmp"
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
		Name: "audio.set_program_volume", Takes: []Column{TextColumn("program"), NumberColumn("volume", Percent), FlagColumn("muted").Optional()}, Table: "audio.programs",
		Changes: func(h *Host, a Args) (Effect, error) {
			all, err := playingPrograms(h)
			if err != nil {
				return Effect{}, err
			}
			// All that it plays is set to the same, and goes back to what the list says of the program.
			now := rowOf(all, "name", a.Text("program"))
			was := math.Round(now.Number("volume"))
			return Effect{
				Of: a.Text("program"), Was: fmt.Sprintf("%.0f%%", was), Now: fmt.Sprintf("%.0f%%", a.Number("volume")),
				Undo: Back("audio.set_program_volume", a.With("volume", min(was, 100)).With("muted", now.Flag("muted"))),
			}, nil
		},
		Run: setProgramVolume,
	})
	Offer(Action{
		Name: "audio.mute_program", Takes: []Column{TextColumn("program"), FlagColumn("on")}, Table: "audio.programs",
		Changes: func(h *Host, a Args) (Effect, error) {
			playing, err := playedBy(h, a.Text("program"))
			loud := slices.ContainsFunc(playing, func(s soundStream) bool { return !s.Mute })
			return turned("audio.mute_program", a.Text("program"), !loud, true, a), err
		},
		Run: func(h *Host, a Args) (string, error) {
			playing, err := playedBy(h, a.Text("program"))
			if err != nil {
				return "", err
			}
			to := either(a.Flag("on"), "1", "0")
			for _, s := range playing {
				if err := h.Run("pactl", "set-sink-input-mute", strconv.Itoa(s.Index), to); err != nil {
					return "", err
				}
			}
			return "", nil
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
	icons := map[string]string{}
	// One is as loud as the loudest that it plays, of what can be heard if there is any.
	heard, silent := map[string]float64{}, map[string]float64{}
	looks, drawn := programLooks(h), newIcons(h)
	for _, s := range playing {
		name := s.program()
		of := heard
		if s.Mute {
			of = silent
		}
		of[name] = max(of[name], s.percent())
		if icons[name] == "" {
			says := s.Properties["application.icon_name"]
			app := looks(s.Properties["application.process.binary"], says, name)
			icons[name] = cmp.Or(app.icon, drawn.of(cmp.Or(says, launcherIcon(h, s.Properties["application.process.id"]))))
		}
	}
	for name, icon := range icons {
		volume, on := heard[name]
		if !on {
			volume = silent[name]
		}
		rows = append(rows, Row{"name": name, "volume": volume, "muted": !on, "icon": icon})
	}
	sortRows(rows, "name")
	return rows, nil
}

func setProgramVolume(h *Host, a Args) (string, error) {
	to := math.Round(a.Number("volume"))
	if to < 0 || to > 100 {
		return "", errors.New("volume must be from 0% to 100%")
	}
	playing, err := playedBy(h, a.Text("program"))
	if err != nil {
		return "", err
	}
	for _, s := range playing {
		id := strconv.Itoa(s.Index)
		if err := h.Run("pactl", "set-sink-input-volume", id, fmt.Sprintf("%.0f%%", to)); err != nil {
			return "", err
		}
		// Whoever turns it up wants to hear it, unless they say that it is muted.
		if mute := a.Flag("muted") || s.Mute && to == 0; mute != s.Mute {
			if err := h.Run("pactl", "set-sink-input-mute", id, either(mute, "1", "0")); err != nil {
				return "", err
			}
		}
	}
	return "", nil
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

// percent is how loud it is on its loudest side, or would be if it weren't muted.
func (s soundStream) percent() float64 {
	var loudest float64
	for _, side := range s.Volume {
		v, _ := strconv.ParseFloat(strings.TrimSpace(strings.TrimSuffix(side.Percent, "%")), 64)
		loudest = max(loudest, v)
	}
	return loudest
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
