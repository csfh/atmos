package search

import (
	"maps"
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// zone is an option of a menu, with its label and its other names, as "Calcutta, Ohio" has them.
func zone(label, also string) metric.Option {
	return metric.Option{Value: label, Label: label, Also: strings.Split(also, ", ")}
}

// labelsOfOptions are the labels of options, in order.
func labelsOfOptions(options []metric.Option) []string {
	var out []string
	for _, o := range options {
		out = append(out, o.Label)
	}
	return out
}

func TestAMenuListsTheLikeliestFirst(t *testing.T) {
	var zones []metric.Option
	for _, name := range []string{
		"Africa/Lusaka",
		"America/Argentina/Tucuman",
		"America/Blanc-Sablon",
		"America/Managua",
		"America/New York",
		"Europe/Copenhagen",
		"Europe/London",
		"US/Eastern",
	} {
		zones = append(zones, metric.Option{Value: name, Label: name})
	}
	for _, c := range []struct {
		query string
		want  []string
	}{
		{"us", []string{"US/Eastern"}},
		{"usa", []string{"Africa/Lusaka"}},
		{"lon", []string{"Europe/London"}},
		{"cuma", []string{"America/Argentina/Tucuman"}},
		{"agen", []string{"Europe/Copenhagen"}},
		{"man", []string{"America/Managua"}},
		{"york ame", []string{"America/New York"}},
		{"copenhagn", []string{"Europe/Copenhagen"}},
		{"lodnno", nil},
		{"kopenhagen", []string{"Europe/Copenhagen"}},
		{"lnodon", []string{"Europe/London"}},
		{"londno", []string{"Europe/London"}},
		{"mars", nil},
	} {
		if got := labelsOfOptions(Options(zones, c.query)); !slices.Equal(got, c.want) {
			t.Errorf("%s: %v, want %v", c.query, got, c.want)
		}
	}
	if got := Options(zones, " "); len(got) != len(zones) {
		t.Errorf("a blank query finds %d of %d", len(got), len(zones))
	}

	// Accents and the long minus need not be typed.
	odd := []metric.Option{
		{Value: "Abidjan, Côte d’Ivoire", Label: "Abidjan, Côte d’Ivoire"},
		{Value: "Español", Label: "Español"},
		{Value: "UTC−5", Label: "UTC−5"},
		{Value: "Türkçe", Label: "Türkçe"},
	}
	for _, c := range []struct {
		query string
		want  int
	}{
		{"cote d'ivoire", 0}, {"espanol", 1}, {"Español", 1}, {"utc-5", 2}, {"turkce", 3}, {"TÜRKÇE", 3},
	} {
		if got := labelsOfOptions(Options(odd, c.query)); !slices.Equal(got, []string{odd[c.want].Label}) {
			t.Errorf("%s: %v, want %v", c.query, got, odd[c.want].Label)
		}
	}

	// What is called just that is before what only begins so.
	fixed := []metric.Option{
		{Value: "UTC−1", Label: "UTC−1"},
		{Value: "UTC", Label: "UTC"},
		{Value: "UTC+1", Label: "UTC+1"},
	}
	if got := Options(fixed, "utc"); len(got) == 0 || got[0].Label != "UTC" {
		t.Errorf("utc finds %v first", got)
	}

	// Other names find it too, below what is called so.
	named := []metric.Option{
		{Value: "Kolkata, India", Label: "Kolkata, India", Also: []string{"Asia/Calcutta"}},
		{Value: "Calcutta, Ohio", Label: "Calcutta, Ohio", Also: []string{""}},
		{Value: "New York", Label: "New York", Also: []string{"US/Eastern"}},
	}
	for _, c := range []struct {
		query string
		want  []string
	}{
		{"calcutta", []string{"Calcutta, Ohio", "Kolkata, India"}},
		{"india asia", []string{"Kolkata, India"}},
		{"eastern", []string{"New York"}},
		{"easten", []string{"New York"}},
	} {
		if got := labelsOfOptions(Options(named, c.query)); !slices.Equal(got, c.want) {
			t.Errorf("%s: %v, want %v", c.query, got, c.want)
		}
	}
}

func TestAMenuTellsWhichOtherNameWasFound(t *testing.T) {
	west := zone("Los Angeles, United States", "America/Los Angeles, San Francisco, San Diego, USA, America")
	danish := zone("Danish", "dk, Dansk, Denmark")
	for _, c := range []struct {
		option *metric.Option
		query  string
		want   string
		found  bool
	}{
		{&west, "san fr", "San Francisco", true},
		{&west, "san", "San Francisco", true},
		{&west, "diego", "San Diego", true},
		{&west, "san fransisco", "San Francisco", true},
		{&west, "america", "America", true},
		{&west, "diego united", "San Diego", true},
		{&west, "los ang", "", false},
		{&west, "los angelse", "", false},
		{&west, "geles", "", false},
		{&west, "", "", false},
		{&danish, "dk", "dk", true},
		{&danish, "dan", "", false},
		{&danish, "DANSK", "Dansk", true},
	} {
		got, ok := KnownAs(*c.option, c.query)
		if ok != c.found || got != c.want {
			t.Errorf("%s: %q %v, want %q %v", c.query, got, ok, c.want, c.found)
		}
	}
}

func TestAMenuThatIsSearchedSaysWhyItFoundAnOption(t *testing.T) {
	all := []metric.Option{zone("Kolkata, India", "Mumbai, New Delhi"), zone("New York", "Eastern Time")}
	got := InMenu(all, "mumbai")
	if want := map[string]string{all[0].Value: "Mumbai"}; got.Says != "1 option" || !maps.Equal(got.Known, want) {
		t.Errorf("%q, known as %v, want %v", got.Says, got.Known, want)
	}
	if got := InMenu(all, "york"); got.Known != nil {
		t.Errorf("found by its own name, but known as %v", got.Known)
	}
}
