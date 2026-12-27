package metrics

import (
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func TestZonesGoByTheirCityAndCountry(t *testing.T) {
	root := t.TempDir()
	write := func(path, text string) {
		t.Helper()
		path = filepath.Join(root, path)
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	write("commands/timedatectl list-timezones", "America/Kentucky/Louisville\nAmerica/New_York\nCST6CDT\nAsia/Singapore\n"+
		"Etc/GMT+5\nEtc/GMT-3\nEtc/UTC\nEurope/Berlin\nEurope/London\nEurope/Stockholm\nFactory\nGB\nUS/Eastern\nUTC\n")
	write("commands/timedatectl show", "Timezone=US/Eastern\n")
	read := func() []Option {
		t.Helper()
		options, err := zones(NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		return options
	}
	// Without the tables all go by their own names.
	if all := read(); len(all) != 13 || !slices.ContainsFunc(all, func(o Option) bool { return o.Label == "America/New York" }) {
		t.Errorf("without tables: %v", all)
	}

	write("usr/share/zoneinfo/iso3166.tab", "# codes\nDE\tGermany\nGB\tBritain (UK)\nSE\tSweden\nSG\tSingapore\nUS\tUnited States\n")
	write("usr/share/zoneinfo/zone.tab", "# zones\nDE\t+5230+01322\tEurope/Berlin\tmost of Germany\n"+
		"GB\t+513030-0000731\tEurope/London\nSE\t+5920+01803\tEurope/Stockholm\nSG\t+0117+10351\tAsia/Singapore\n"+
		"US\t+404251-0740023\tAmerica/New_York\tEastern (most areas)\nUS\t+381515-0854534\tAmerica/Kentucky/Louisville\n")
	write("usr/share/zoneinfo/tzdata.zi", "# version 1\nZ America/New_York -4:56:2 - LMT 1883\nL America/New_York US/Eastern\n"+
		"L Europe/Berlin Europe/Stockholm\nL Europe/London GB\nL Etc/UTC UTC\n")
	names := func(all string) []string { return strings.Split(all, ", ") }
	want := []Option{
		{Value: "Europe/Berlin", Label: "Berlin, Germany", Also: names("Europe/Berlin, " + placesAlso["Europe/Berlin"] + ", Deutschland")},
		{Value: "Europe/London", Label: "London, United Kingdom", Also: names("Europe/London, GB, " + placesAlso["Europe/London"] + ", " + countryAlso["GB"])},
		{Value: "America/Kentucky/Louisville", Label: "Louisville, Kentucky, United States", Also: names("America/Kentucky/Louisville, USA, US, America, American")},
		{Value: "America/New_York", Label: "New York, United States", Also: names("America/New York, US/Eastern, " + placesAlso["America/New_York"] + ", USA, US, America, American")},
		{Value: "Asia/Singapore", Label: "Singapore", Also: names("Asia/Singapore")},
		{Value: "Europe/Stockholm", Label: "Stockholm, Sweden", Also: names("Europe/Stockholm, " + placesAlso["Europe/Stockholm"])},
		{Value: "Etc/GMT+5", Label: "UTC−5", Also: names("UTC-5, GMT-5")},
		{Value: "Etc/UTC", Label: "UTC", Also: names("Etc/UTC, UTC")},
		{Value: "Etc/GMT-3", Label: "UTC+3", Also: names("UTC+3, GMT+3")},
		{Value: "CST6CDT", Label: "CST6CDT", Also: names("CST6CDT")},
	}
	got := read()
	if len(got) != len(want) {
		t.Fatalf("got %d zones: %v", len(got), got)
	}
	for i := range want {
		if !reflect.DeepEqual(got[i], want[i]) {
			t.Errorf("got %+v, want %+v", got[i], want[i])
		}
	}
	// One that was set by an old name is still one of those offered.
	if now, err := zone(NewHost(root, time.Now())); err != nil || now != "America/New_York" {
		t.Errorf("set is %q, %v", now, err)
	}
}

// Layouts, languages, and formats are found by their countries and by what their languages call themselves.
func TestNamesThatPeopleUse(t *testing.T) {
	root := machine(t, "before")
	table := filepath.Join(root, "usr/share/zoneinfo/iso3166.tab")
	if err := os.MkdirAll(filepath.Dir(table), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(table, []byte("DK\tDenmark\nGB\tBritain (UK)\nUS\tUnited States\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	h := NewHost(root, time.Now())
	also := func(find func(*Host) ([]Option, error), value string) string {
		all, err := find(h)
		i := slices.IndexFunc(all, func(o Option) bool { return o.Value == value })
		if err != nil || i < 0 {
			t.Fatalf("no %s: %v, %v", value, err, all)
		}
		return strings.Join(all[i].Also, "|")
	}
	for _, c := range []struct{ got, want string }{
		{also(keyboardLayouts, "dk"), "dk|Dansk|Denmark"},
		{also(formats, "da"), "Dansk|Denmark"},
		{also(languages, "da"), "Dansk|Denmark"},
		{also(formats, "en-US"), "United States|USA|US|America|American"},
	} {
		if c.got != c.want {
			t.Errorf("got %q, want %q", c.got, c.want)
		}
	}
}
