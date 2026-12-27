package metrics

import (
	"cmp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{Name: "audio.microphone_use", On: recordings, Keep: NoHistory, Read: usesMicrophone})
}

// recordings is when programs start or stop to record.
var recordings = Told(polled, func(line string) bool {
	return strings.Contains(line, " on source-output #") || strings.Contains(line, " on server #")
}, "pactl", "subscribe")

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
