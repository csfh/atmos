package metrics

import (
	"errors"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "film.decoding", On: Files(polled, mpvFile), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options("no", "Processor", "auto-safe", "Graphics card, where it is reliable", "auto", "Graphics card, wherever it can")
			now, err := mpvOption(h, "hwdec")
			if now == "" {
				now = "no"
			}
			return withOption(all, now, now), err
		},
		Read: func(h *Host) (string, error) {
			now, err := mpvOption(h, "hwdec")
			if now == "" {
				now = "no" // as mpv has it
			}
			return now, err
		},
		Write: func(h *Host, to string) error {
			if err := oneWord(to); err != nil {
				return err
			}
			if to == "no" {
				to = ""
			}
			return setMpvOption(h, "hwdec", to)
		},
	})
	for name, option := range map[string]string{"film.audio_languages": "alang", "film.subtitle_languages": "slang"} {
		Register(Text{
			Name: name, On: Files(polled, mpvFile), Keep: NoHistory,
			Read: func(h *Host) (string, error) { return mpvOption(h, option) },
			Check: func(list string) error {
				if list != "" && !languageList.MatchString(list) {
					return errors.New("enter language codes with commas between them, such as en, da")
				}
				return nil
			},
			Form:  func(_ *Host, list string) string { return strings.ReplaceAll(list, " ", "") },
			Write: func(h *Host, list string) error { return setMpvOption(h, option, list) },
		})
	}
}

const mpvFile = ".config/mpv/mpv.conf"

var languageList = regexp.MustCompile(`^[a-zA-Z]{2,3}(-[a-zA-Z0-9]+)*(\s*,\s*[a-zA-Z]{2,3}(-[a-zA-Z0-9]+)*)*$`)

// mpvLines are the lines of its settings, and how many of them are for everything. What comes after the first
// [profile] is only for that.
func mpvLines(text string) (lines []string, general int) {
	lines = linesOf(text)
	general = slices.IndexFunc(lines, func(l string) bool { return strings.HasPrefix(strings.TrimSpace(l), "[") })
	if general < 0 {
		general = len(lines)
	}
	return lines, general
}

func mpvKey(line string) (key, value string) {
	key, value, _ = strings.Cut(line, "=")
	value, _, _ = strings.Cut(value, " #")
	return strings.TrimPrefix(strings.TrimSpace(key), "--"), strings.Trim(strings.TrimSpace(value), `"'`)
}

func mpvOption(h *Host, option string) (string, error) {
	if !h.Has("mpv") {
		return "", Absent("mpv is not installed")
	}
	text, err := h.Text(h.Home(mpvFile))
	lines, general := mpvLines(text)
	found := ""
	for _, l := range lines[:general] {
		if key, value := mpvKey(l); key == option {
			found = value
		}
	}
	return found, err
}

func setMpvOption(h *Host, option, to string) error {
	return h.Edit(h.Home(mpvFile), func(text string) (string, error) {
		lines, general := mpvLines(text)
		line := ""
		if to != "" {
			line = option + "=" + to
		}
		sets := func(l string) bool { key, _ := mpvKey(l); return key == option }
		return fileOf(slices.Concat(withLine(lines[:general], sets, line), lines[general:])), nil
	})
}
