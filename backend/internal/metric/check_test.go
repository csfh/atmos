package metric

import (
	"strings"
	"testing"
	"time"
)

func TestCheckRefusesBadDefinitions(t *testing.T) {
	yes := func(*Host) (bool, error) { return true, nil }
	name := func(*Host) (string, error) { return "a", nil }
	rows := func(*Host) ([]Row, error) { return nil, nil }
	often := Every(time.Second)
	good := Timeseries{Name: "a.b", Unit: Count, Every: time.Second, Read: one(1), Keep: LatestOnly()}
	table := Table{Name: "a.b", Columns: []Column{TextColumn("id"), FlagColumn("on"), ListColumn("in"), OptionsColumn("options")}, Key: "id", On: often, Read: rows}
	for _, d := range []Definition{
		good, table, Fact{Name: "a.b", Read: name}, Toggle{Name: "a.b", On: Service("x.y"), Read: yes, Keep: NoHistory},
		Choice{Name: "a.b", Options: []string{"a", "b"}, On: often, Read: name, Keep: NoHistory},
		Choice{Name: "a.b", Find: func(*Host) ([]Option, error) { return nil, nil }, On: often, Read: name, Keep: NoHistory},
		Level{Name: "a.b", Unit: Percent, Max: 1, On: often, Read: func(*Host) (float64, error) { return 0, nil }, Keep: NoHistory},
		Text{Name: "a.b", On: often, Read: name, Keep: NoHistory},
	} {
		if err := validate(d.metric()); err != nil {
			t.Error(err)
		}
	}
	but := func(change func(*Timeseries)) Definition { d := good; change(&d); return d }
	columns := func(key string, c ...Column) Definition { d := table; d.Key, d.Columns = key, c; return d }
	shared := Share(func(*Host) (map[string]Counter, error) { return nil, nil })
	rated := Rate(func(*Host) (map[string]float64, error) { return nil, nil })
	hour := time.Hour
	for _, c := range []struct {
		want string
		d    Definition
	}{
		{"lower-case words", but(func(d *Timeseries) { d.Name = "CPU" })},
		{"no unit", but(func(d *Timeseries) { d.Unit = Unit{} })},
		{"no interval", but(func(d *Timeseries) { d.Every = 0 })},
		{"no callback", but(func(d *Timeseries) { d.Read = Reader{} })},
		{"no pruning", but(func(d *Timeseries) { d.Keep = Keep{} })},
		{"but only reads", but(func(d *Timeseries) { d.Keep = Record(time.Millisecond, hour) })},
		{"at least one", but(func(d *Timeseries) { d.Keep = Record(hour, time.Second) })},
		{"no longer than", but(func(d *Timeseries) { d.Keep = Record(time.Minute, hour).ThenAverage(time.Second, 2*hour) })},
		{"expire before", but(func(d *Timeseries) { d.Keep = Record(time.Second, hour).ThenAverage(time.Minute, time.Minute) })},
		{"Share gives", but(func(d *Timeseries) { d.Read = shared })},
		{"Rate gives", but(func(d *Timeseries) { d.Read = rated })},
		{"no callback", Toggle{Name: "a.b", On: often, Keep: NoHistory}},
		{"nothing says when", Toggle{Name: "a.b", Read: yes, Keep: 1}},
		{"no service", Toggle{Name: "a.b", On: Service(""), Read: yes, Keep: 1}},
		{"no pruning", Toggle{Name: "a.b", On: often, Read: yes}},
		{"all day", Toggle{Name: "a.b", On: often, Read: yes, Keep: 1}},
		{"different options", Choice{Name: "a.b", Options: []string{"a", "a"}, On: often, Read: name, Keep: NoHistory}},
		{"above Min", Level{Name: "a.b", Unit: Percent, On: often, Read: func(*Host) (float64, error) { return 0, nil }, Keep: NoHistory}},
		{"no callback", Fact{Name: "a.b"}},
		{"no callback", Table{Name: "a.b", On: often}},
		{"same name", columns("id", TextColumn("id"), TextColumn("id"))},
		{"Key must", columns("nope", TextColumn("id"))},
		{"Key must", columns("id", TextColumn("id").Optional())},
		{"Key must", columns("on", FlagColumn("on"))},
		{"Key must", columns("in", ListColumn("in"))},
		{"a column is", columns("id", TextColumn("id"), TextColumn("Bad Name"))},
	} {
		if err := validate(c.d.metric()); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("want an error with %q, got %v", c.want, err)
		}
	}
}
