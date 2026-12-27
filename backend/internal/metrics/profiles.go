package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const profileFolder = ".config/atmos/profiles"

var profileName = regexp.MustCompile(`^[\p{L}\p{N}][\p{L}\p{N} _-]{0,39}$`)

func init() {
	Register(Table{
		Name: "profiles.saved", On: Every(5 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("settings", Count), FlagColumn("active"), ListColumn("differs")},
		Read:    profiles,
	})
	// Both save the settings as they are, unless others are given, as JSON.
	takes := []Column{TextColumn("name"), TextColumn("settings").Optional()}
	Offer(Action{
		Name: "profiles.save", Takes: takes,
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: a.Text("name"), Undo: Back("profiles.remove", Args{"name": a.Text("name")})}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", saveProfile(h, a, true) },
	})
	Offer(Action{
		Name: "profiles.update", Takes: takes, Changes: profileBack("profiles.update"),
		Run: func(h *Host, a Args) (string, error) { return "", saveProfile(h, a, false) },
	})
	Offer(Action{
		Name: "profiles.use", Takes: []Column{TextColumn("name")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: a.Text("name"), Settings: carried}, nil
		},
		Run: func(h *Host, a Args) (string, error) {
			text, err := profile(h, a.Text("name"))
			if err != nil {
				return "", err
			}
			return put(h, text)
		},
	})
	Offer(Action{
		Name: "profiles.remove", Takes: []Column{TextColumn("name")}, Changes: profileBack("profiles.save"),
		Run: func(h *Host, a Args) (string, error) {
			file, err := profileFile(h, a.Text("name"))
			if err != nil {
				return "", err
			}
			return "", h.Edit(file, func(string) (string, error) { return "", nil })
		},
	})
}

func profileFile(h *Host, name string) (string, error) {
	if !profileName.MatchString(name) {
		return "", About("name", errors.New("a name can have up to 40 letters, digits, spaces, dashes, and underscores"))
	}
	return h.Home(profileFolder + "/" + name + ".json"), nil
}

// profile are the settings in one, as JSON.
func profile(h *Host, name string) (string, error) {
	file, err := profileFile(h, name)
	if err != nil {
		return "", err
	}
	text, err := h.File(file)
	if err != nil {
		return "", About("name", fmt.Errorf("there is no profile called %s", name))
	}
	return string(text), nil
}

// profileBack is what changes a profile whose settings this action brings back.
func profileBack(action string) func(*Host, Args) (Effect, error) {
	return func(h *Host, a Args) (Effect, error) {
		name := a.Text("name")
		settings, err := profile(h, name)
		return Effect{Of: name, Undo: Back(action, Args{"name": name, "settings": settings})}, err
	}
}

// saveProfile puts settings in a new profile, or in one that is there.
func saveProfile(h *Host, a Args, anew bool) error {
	name, settings := a.Text("name"), a.Text("settings")
	file, err := profileFile(h, name)
	if err != nil {
		return err
	}
	if settings != "" {
		if _, err := readSettings(settings); err != nil {
			return About("settings", err)
		}
	}
	return h.Edit(file, func(had string) (string, error) {
		switch {
		case anew && had != "":
			return "", About("name", fmt.Errorf("a profile called %s already exists", name))
		case !anew && had == "":
			return "", About("name", fmt.Errorf("there is no profile called %s", name))
		case settings != "":
			return settings, nil
		}
		return gather(h)
	})
}

// profiles lists them, with the settings that each would change, in the order in which it does.
func profiles(h *Host) ([]Row, error) {
	names, err := h.List(h.Home(profileFolder))
	if err != nil {
		return nil, err
	}
	var rows []Row
	now := map[string]any{}
	for _, file := range names {
		name, ok := strings.CutSuffix(file, ".json")
		if !ok || !profileName.MatchString(name) {
			continue
		}
		text, err := h.File(h.Home(profileFolder + "/" + file))
		if err != nil {
			return nil, err
		}
		var settings map[string]any
		if json.Unmarshal(text, &settings) != nil {
			continue
		}
		differs := differing(h, settings, now)
		active := len(settings) > 0 && len(differs) == 0
		for key := range settings {
			active = active && slices.Contains(carried, key)
		}
		rows = append(rows, Row{"name": name, "settings": float64(len(settings)), "active": active, "differs": differs})
	}
	sortRows(rows, "name")
	return rows, nil
}
