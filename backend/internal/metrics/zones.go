package metrics

import (
	"cmp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// zoneTables is what the system knows about time zones beside their names. All of it is missing where
// the tables are, and then the zones go by their own names.
type zoneTables struct {
	// country is where a zone is, for those that are in one.
	country map[string]string
	// code is that of its country, such as "DK".
	code map[string]string
	// now is what a zone with an old name is called today.
	now map[string]string
}

func zonesKnown(h *Host) zoneTables {
	known := zoneTables{country: map[string]string{}, code: map[string]string{}, now: map[string]string{}}
	names := countries(h)
	systemTable(h, "zone.tab", "\t", func(cells []string) {
		if len(cells) >= 3 && names[cells[0]] != "" {
			known.country[cells[2]], known.code[cells[2]] = names[cells[0]], cells[0]
		}
	})
	// "L America/New_York US/Eastern"
	systemTable(h, "tzdata.zi", " ", func(cells []string) {
		if len(cells) == 3 && cells[0] == "L" {
			known.now[cells[2]] = cells[1]
		}
	})
	return known
}

// today is the present name of a zone. Many of those with a country share the clock of another one,
// but they aren't old names for it.
func (known zoneTables) today(zone string) string {
	for range 5 {
		to := known.now[zone]
		if known.country[zone] != "" || to == "" {
			break
		}
		zone = to
	}
	return zone
}

// label is what people call a zone: "Louisville, Kentucky, United States" for
// America/Kentucky/Louisville.
func (known zoneTables) label(zone string) string {
	country := known.country[zone]
	if country == "" {
		if hours, ok := fixedHours(zone); ok && hours != 0 {
			return "UTC" + strings.Replace(signed(hours), "-", "−", 1)
		}
		return strings.TrimPrefix(spaced(zone), "Etc/")
	}
	parts := strings.Split(spaced(zone), "/")[1:]
	slices.Reverse(parts)
	parts = slices.DeleteFunc(parts, func(part string) bool { return part == country })
	return strings.Join(append(parts, country), ", ")
}

func spaced(zone string) string { return strings.ReplaceAll(zone, "_", " ") }

func signed(hours int) string {
	if hours > 0 {
		return "+" + strconv.Itoa(hours)
	}
	return strconv.Itoa(hours)
}

// fixedHours is how far ahead of UTC a zone without a place is, all year. Their names have it the
// other way around: Etc/GMT+5 is five hours behind.
func fixedHours(zone string) (int, bool) {
	name, ok := strings.CutPrefix(zone, "Etc/")
	if !ok {
		return 0, false
	}
	if name == "UTC" || name == "GMT" {
		return 0, true
	}
	behind, err := strconv.Atoi(strings.TrimPrefix(name, "GMT"))
	return -behind, err == nil
}

// zones offers each time zone once, by its present name: those of a place by their city, after them
// those with a fixed distance to UTC, and last a few that are only codes.
func zones(h *Host) ([]Option, error) {
	out, err := h.CommandOf("/usr/share/zoneinfo/tzdata.zi", "timedatectl", "list-timezones")
	if err != nil {
		return nil, err
	}
	known := zonesKnown(h)
	also := map[string][]string{}
	var all []string
	for _, zone := range strings.Fields(out) {
		today := known.today(zone)
		also[today] = append(also[today], spaced(zone))
		// "Factory" is what a clock has that nobody has set.
		if zone == today && zone != "Factory" {
			all = append(all, zone)
		}
	}
	options := make([]Option, 0, len(all))
	for _, zone := range all {
		if hours, ok := fixedHours(zone); ok && hours != 0 {
			// Not by its own name: who looks for "GMT+1" wants the clock an hour ahead, and Etc/GMT+1 is behind.
			also[zone] = []string{"UTC" + signed(hours), "GMT" + signed(hours)}
		}
		also[zone] = append(also[zone], placesAlso[zone], countryAlso[known.code[zone]])
		options = append(options, Option{Value: zone, Label: known.label(zone), Also: foundBy(also[zone]...)})
	}
	place := func(o Option) (group, hours int) {
		if known.country[o.Value] != "" {
			return 0, 0
		}
		if hours, ok := fixedHours(o.Value); ok {
			return 1, hours
		}
		return 2, 0
	}
	slices.SortStableFunc(options, func(a, b Option) int {
		aGroup, aHours := place(a)
		bGroup, bHours := place(b)
		return cmp.Or(cmp.Compare(aGroup, bGroup), cmp.Compare(aHours, bHours),
			cmp.Compare(strings.ToLower(a.Label), strings.ToLower(b.Label)))
	})
	return options, nil
}

// zone is the present name of the time zone that is set, so that it is one of those offered.
func zone(h *Host) (string, error) {
	set, err := shown(h, "Timezone", "timedatectl", "show")
	if err != nil {
		return "", err
	}
	return zonesKnown(h).today(set), nil
}

func init() {
	Register(Choice{
		Name: "system.timezone", On: Every(5 * time.Second), Keep: NoHistory,
		Find: zones,
		Read: zone,
		Write: func(h *Host, zone string) error {
			if err := asking(h, "timedatectl", "set-timezone", zone); err != nil {
				return err
			}
			// Or the clock on the bar goes on in the old one for up to a minute. There may be no bar.
			_ = h.Run("omarchy-shell", "-q", "omarchy.clock", "refresh")
			return nil
		},
	})
	Register(Toggle{
		Name: "system.network_time", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := shown(h, "NTP", "timedatectl", "show")
			return v == "yes", err
		},
		Write: func(h *Host, on bool) error { return asking(h, "timedatectl", "set-ntp", strconv.FormatBool(on)) },
	})
	Register(Text{
		Name: "system.clock", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if on, err := shown(h, "NTP", "timedatectl", "show"); err != nil {
				return "", err
			} else if on != "yes" {
				return "Set manually", nil
			}
			right, err := shown(h, "NTPSynchronized", "timedatectl", "show")
			if err != nil {
				return "", err
			}
			if right != "yes" {
				return "Not synchronized", nil
			}
			return "Synchronized", nil
		},
	})
	// It asks for the time as it starts, where it would else wait for longer after each time that it got no answer.
	Offer(Action{Name: "system.synchronize_clock", Run: func(h *Host, _ Args) (string, error) {
		return "", asking(h, "systemctl", "restart", "systemd-timesyncd.service")
	}})
}
