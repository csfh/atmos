package metrics

import (
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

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

// throughALSA is how a program is called that knows neither PipeWire nor PulseAudio.
var throughALSA = regexp.MustCompile(`^(?:ALSA plug-in|PipeWire ALSA) \[(.+)\]$`)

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
