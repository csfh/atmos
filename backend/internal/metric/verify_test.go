package metric

import (
	"math"
	"testing"
)

// What a callback returns must be what the definition says.
func TestVerify(t *testing.T) {
	choice := Metric{Kind: KindChoice, Options: []string{"a", "b"}}
	others := Metric{Kind: KindChoice, Options: []string{"a", "b"}, Others: true}
	table := Metric{Kind: KindTable, Key: "id", Columns: []Column{TextColumn("id"), NumberColumn("n", Count).Optional()}}
	value := func(v any) sample { return sample{values: Values{"": v}} }
	for _, c := range []struct {
		m    Metric
		s    sample
		good bool
	}{
		{Metric{Kind: KindToggle}, value(true), true},
		{Metric{Kind: KindToggle}, value(1.0), false},
		{Metric{Kind: KindLevel}, value(math.Inf(1)), false},
		{choice, value("b"), true},
		{choice, value("c"), false},
		{others, value("c"), true},
		{others, value(""), false},
		{others, value("Usage: choose a or b"), false},
		{table, sample{rows: []Row{{"id": "x", "n": 1.0}, {"id": "y"}}}, true},
		{table, sample{rows: []Row{{"n": 1.0}}}, false},
		{table, sample{rows: []Row{{"id": "x"}, {"id": "x"}}}, false},
		{table, sample{rows: []Row{{"id": "x", "n": "1"}}}, false},
		{table, sample{rows: []Row{{"id": "x", "extra": true}}}, false},
	} {
		if err := c.m.verify(c.s); (err == nil) != c.good {
			t.Errorf("%s %v gave %v", c.m.Kind, c.s, err)
		}
	}
}

// A window gets lists as they are, so one that isn't there would be another thing than an empty one.
func TestAColumnHoldsWhatItSays(t *testing.T) {
	m := Table{
		Name: "a.b", Columns: []Column{TextColumn("id"), ListColumn("in").Optional(), OptionsColumn("options").Optional()}, Key: "id",
	}.metric()
	for _, c := range []struct {
		row  Row
		fits bool
	}{
		{Row{"id": "a"}, true},
		{Row{"id": "a", "in": []string{}, "options": []Option{}}, true},
		{Row{"id": "a", "in": []string{"b c"}, "options": []Option{{Value: "b", Label: "B"}}}, true},
		{Row{"id": "a", "in": []string(nil)}, false},
		{Row{"id": "a", "options": []Option(nil)}, false},
		{Row{"id": "a", "in": "b c"}, false},
		{Row{"id": "a", "options": []string{"b"}}, false},
		{Row{"id": []string{"a"}}, false},
	} {
		if err := m.verifyRows([]Row{c.row}); (err == nil) != c.fits {
			t.Errorf("%v: %v", c.row, err)
		}
	}
}
