package metrics

import (
	"cmp"
	"encoding/json"
	"fmt"
	"maps"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "system.language", On: Every(5 * time.Second), Keep: NoHistory,
		Find:  languages,
		Read:  language,
		Write: func(h *Host, code string) error { return asking(h, "omarchy-language", code) },
	})
	Register(Choice{
		Name: "system.formats", On: Every(5 * time.Second), Keep: NoHistory,
		Find: formats,
		Read: func(h *Host) (string, error) {
			sign := h.SignOf(append(formatFiles, h.Home(".config/uwsm/env.d/51-omarchy-region"))...)
			out, err := h.CommandWhile(sign, "omarchy-region-formats")
			return strings.TrimSpace(out), err
		},
		Write: func(h *Host, code string) error { return asking(h, "omarchy-region-formats", code) },
	})
}

// formatFiles are what Omarchy knows of regional formats.
var formatFiles = []string{omarchyShare + "default/i18n/locales.json", omarchyShare + "default/i18n/regions.json", omarchyShare + "default/i18n/format-samples.json"}

func language(h *Host) (string, error) {
	sign := h.SignOf(formatFiles[0], h.Home(".config/omarchy/language"))
	out, err := h.CommandWhile(sign, "omarchy-language")
	return strings.TrimSpace(out), err
}

// formats are the ways to write dates and numbers, each with an example. Those of a language go by its English
// name, as they do in the list of languages.
func formats(h *Host) ([]Option, error) {
	var known map[string]struct{ EnglishName, Locale string }
	var examples map[string]string
	// Without these files there are still the names that the command gives.
	for i, into := range map[int]any{0: &known, 2: &examples} {
		if data, err := h.File(formatFiles[i]); err == nil {
			if err := json.Unmarshal(data, into); err != nil {
				return nil, fmt.Errorf("%s: %w", formatFiles[i], err)
			}
		}
	}
	same := opt("default", "Same as the language")
	if now, err := language(h); err == nil {
		same.About = examples[known[now].Locale]
	}
	options := []Option{same}
	places := countries(h)
	out, err := h.CommandWhile(h.SignOf(formatFiles...), "omarchy-region-formats", "list")
	for l := range strings.Lines(out) {
		f := strings.Split(strings.TrimSpace(l), "\t")
		if len(f) < 2 {
			continue
		}
		option := opt(f[0], f[1])
		if name := known[f[0]].EnglishName; name != "" {
			option.Label, option.Also = name, f[1]
		}
		if len(f) > 2 {
			option.About = f[2]
		}
		// A region is called by its locale, such as "en-US".
		country := countryOf(cmp.Or(known[f[0]].Locale, strings.ReplaceAll(f[0], "-", "_")))
		option.Also = foundBy(option.Also, places[country], countryAlso[country])
		options = append(options, option)
	}
	return options, err
}

// ownNames is what languages call themselves, by their English names: "Dansk" for Danish.
func ownNames(h *Host) map[string]string {
	var known map[string]struct{ Name, EnglishName string }
	own := map[string]string{}
	if data, err := h.File(formatFiles[0]); err == nil && json.Unmarshal(data, &known) == nil {
		// Always the same one of the two for Chinese.
		for _, code := range slices.Sorted(maps.Keys(known)) {
			l := known[code]
			own[withoutAside(l.EnglishName)] = withoutAside(l.Name)
		}
	}
	return own
}

// withoutAside is a name without what follows it in brackets.
func withoutAside(name string) string {
	name, _, _ = strings.Cut(name, " (")
	return name
}

// languages are those that Omarchy speaks, by their English names.
func languages(h *Host) ([]Option, error) {
	var known map[string]struct{ Locale string }
	if data, err := h.File(formatFiles[0]); err == nil {
		// It is only for the countries, which a search can do without.
		_ = json.Unmarshal(data, &known)
	}
	places := countries(h)
	out, err := h.CommandWhile(h.SignOf(formatFiles[0]), "omarchy-language", "list")
	var options []Option
	for l := range strings.Lines(out) {
		f := strings.Split(strings.TrimSpace(l), "\t")
		if len(f) < 3 {
			continue
		}
		country := countryOf(known[f[1]].Locale)
		// Not every script can be drawn in the window, so its own name is only there to be searched for.
		options = append(options, Option{Value: f[1], Label: f[2], Also: foundBy(f[0], places[country], countryAlso[country])})
	}
	return options, err
}
