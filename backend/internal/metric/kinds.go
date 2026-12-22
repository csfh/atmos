package metric

import (
	"encoding/json"
	"time"
)

// Definition is a kind of data atmosd can report: a Timeseries, Toggle, Choice, Level, Fact or
// Table. Each has only the fields that make sense for it, so a Toggle with a unit does not
// compile.
type Definition interface{ metric() Metric }

type Kind string

const (
	KindTimeseries Kind = "timeseries"
	KindToggle     Kind = "toggle"
	KindChoice     Kind = "choice"
	KindLevel      Kind = "level"
	KindFact       Kind = "fact"
	KindTable      Kind = "table"
)

// Timeseries is a number that is read on a beat and can be charted, such as processor usage.
type Timeseries struct {
	Name  string
	Unit  Unit
	Every time.Duration
	Read  Reader
	Keep  Keep
}

// Toggle is something that is on or off, such as Bluetooth.
type Toggle struct {
	Name string
	On   Source
	Read func(*Host) (bool, error)
	Keep Changes
}

// Choice is one of a few named options, such as the power profile. A reading outside Options is
// reported as a failure.
type Choice struct {
	Name    string
	Options []string
	On      Source
	Read    func(*Host) (string, error)
	Keep    Changes
}

// Level is a number that is set, within a range, such as the volume. A reading outside the range
// is still reported: the range is what a slider offers, not what the machine can do.
type Level struct {
	Name string
	Unit Unit
	Min  float64
	Max  float64
	On   Source
	Read func(*Host) (float64, error)
	Keep Changes
}

// Fact is text that doesn't change while the machine runs, such as its model. It is read once
// each time somebody starts watching, and has no history.
type Fact struct {
	Name string
	Read func(*Host) (string, error)
}

// Table is a list of items with typed columns, such as Bluetooth devices. Only the current rows
// are kept.
type Table struct {
	Name    string
	Columns []Column
	// Key names the column that tells rows apart.
	Key  string
	On   Source
	Read func(*Host) ([]Row, error)
}

// Row is one item of a Table by column name.
type Row map[string]any

// Column is made with NumberColumn, FlagColumn or TextColumn.
type Column struct {
	Name         string
	MayBeMissing bool
	unit         Unit
	holds        holds
}

func NumberColumn(name string, unit Unit) Column { return Column{Name: name, unit: unit} }
func FlagColumn(name string) Column              { return Column{Name: name, holds: flag} }
func TextColumn(name string) Column              { return Column{Name: name, holds: text} }

// Optional marks a column that some rows leave out.
func (c Column) Optional() Column { c.MayBeMissing = true; return c }

// Holds is "number", "flag" or "text".
func (c Column) Holds() string { return c.holds.String() }

func (c Column) MarshalJSON() ([]byte, error) {
	out := map[string]any{"name": c.Name, "holds": c.Holds()}
	if c.unit != (Unit{}) {
		out["unit"] = c.unit
	}
	if c.MayBeMissing {
		out["optional"] = true
	}
	return json.Marshal(out)
}

func (t Timeseries) metric() Metric {
	return Metric{Name: t.Name, Kind: KindTimeseries, Unit: t.Unit, When: Every(t.Every), Read: t.Read, Keep: t.Keep}
}

func (t Toggle) metric() Metric {
	return Metric{Name: t.Name, Kind: KindToggle, When: t.On, Read: single(t.Read), Keep: t.Keep.keep()}
}

func (c Choice) metric() Metric {
	return Metric{
		Name: c.Name, Kind: KindChoice, Options: c.Options, When: c.On, Read: single(c.Read), Keep: c.Keep.keep(),
	}
}

func (l Level) metric() Metric {
	return Metric{
		Name: l.Name, Kind: KindLevel, Unit: l.Unit, Min: l.Min, Max: l.Max, When: l.On, Read: single(l.Read),
		Keep: l.Keep.keep(),
	}
}

func (f Fact) metric() Metric { return Metric{Name: f.Name, Kind: KindFact, Read: single(f.Read)} }

func (t Table) metric() Metric {
	return Metric{
		Name: t.Name, Kind: KindTable, Columns: t.Columns, Key: t.Key, When: t.On, Read: tabled(t.Read),
		Keep: LatestOnly(),
	}
}
