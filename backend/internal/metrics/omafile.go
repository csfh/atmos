package metrics

import (
	"errors"
	"fmt"
	"os"
	"path"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "omafile.save", Takes: []Column{TextColumn("file")}, Run: func(h *Host, a Args) (string, error) {
		file, err := chosen(h, a.Text("file"))
		if err != nil {
			return "", About("file", err)
		}
		settings, err := gather(h)
		if err != nil {
			return "", err
		}
		err = h.Edit(file, func(had string) (string, error) {
			if had != "" && !strings.Contains(had, omafileStart) {
				return "", errors.New("a file with that name already exists")
			}
			if before, rest, ok := strings.Cut(had, omafileStart); ok { // what was written around it stays
				_, after, _ := strings.Cut(rest, omafileEnd)
				return before + omafileStart + settings + omafileEnd + after, nil
			}
			return "# My Omarchy\n\nOpen this file on the Omafile page of Atmos to use these settings.\n\n" + omafileStart + settings + omafileEnd + "\n", nil
		})
		return "Saved to " + file, About("file", err)
	}})
	Offer(Action{
		Name: "omafile.use", Takes: []Column{TextColumn("file"), FlagColumn("check")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			if a.Flag("check") { // it only says what it would change
				return Effect{}, nil
			}
			return Effect{Of: path.Base(a.Text("file")), Settings: carried}, nil
		},
		Run: func(h *Host, a Args) (string, error) {
			settings, err := omafile(h, a.Text("file"))
			if err != nil {
				return "", About("file", err)
			}
			if a.Flag("check") {
				wanted, err := readSettings(settings)
				if err != nil {
					return "", err
				}
				differs := differing(h, wanted, map[string]any{})
				if len(differs) == 0 {
					return "Nothing in this file would change your settings.", nil
				}
				h.WouldChange(differs)
				return "", nil
			}
			return put(h, settings)
		},
	})
}

// An Omafile is Markdown with the settings in a block, so it can be read and explained too.
const omafileStart, omafileEnd = "```json omafile\n", "\n```"

// omafile are the settings in one, as JSON.
func omafile(h *Host, typed string) (string, error) {
	file, err := chosen(h, typed)
	if err != nil {
		return "", err
	}
	if info, err := os.Stat(h.Path(file)); err != nil || !info.Mode().IsRegular() || info.Size() > 1<<20 {
		return "", fmt.Errorf("there is no Omafile at %s", file)
	}
	text, err := h.File(file)
	if err != nil {
		return "", err
	}
	_, settings, ok := strings.Cut(string(text), omafileStart)
	if !ok {
		return "", fmt.Errorf("%s is not an Omafile", file)
	}
	settings, _, _ = strings.Cut(settings, omafileEnd)
	return settings, nil
}
