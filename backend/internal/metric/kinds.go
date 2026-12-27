package metric

import (
	"cmp"
	"maps"
	"path"
	"time"
)

// Definition is a kind of data atmosd can report: a Timeseries, Toggle, Choice, Level, Fact or
// Table. Each has only the fields that make sense for it, so a Toggle with a unit does not
// compile.
type Definition interface{ metric() Metric }

// Kind is which of the definitions a metric was made with.
type Kind string

const (
	KindTimeseries Kind = "timeseries"
	KindToggle     Kind = "toggle"
	KindChoice     Kind = "choice"
	KindLevel      Kind = "level"
	KindText       Kind = "text"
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
//
// Like every kind with a Write, it can be changed when it has one. Write only makes the change:
// the engine reads the value back and reports a failure when the machine says something else.
type Toggle struct {
	Name  string
	On    Source
	Read  func(*Host) (bool, error)
	Write func(*Host, bool) error
	Trial Trial
	Keep  Changes
}

// Choice is one of a few named options, such as the power profile. Give Options when they are
// always the same, and a reading outside them is a failure. Give Find when they depend on the
// machine, such as the installed themes. Others is that it may have been set elsewhere to what isn't
// among the Options, which is then reported, but can't be chosen. One that Find leaves out can only come back.
// Called names such a one.
type Choice struct {
	Name    string
	Options []string
	Others  bool
	Find    func(*Host) ([]Option, error)
	Called  func(string) string
	On      Source
	Read    func(*Host) (string, error)
	Write   func(*Host, string) error
	Trial   Trial
	Keep    Changes
}

// Option is one that Find found.
type Option struct {
	Value string `json:"value"`
	Label string `json:"label"`
	// Icon is a picture of it, a PNG or JPEG file, if it has one.
	Icon string `json:"icon,omitempty"`
	// Also has other names of it, which a search finds it by.
	Also []string `json:"also,omitempty"`
	// About tells more of it, below its label.
	About string `json:"about,omitempty"`
}

// Level is a number that is set, within a range, such as the volume. A reading outside the range
// is still reported: the range is what a slider offers, not what the machine can do. Step is how
// finely it is set, 1 when left out. Also has values that the slider doesn't offer, but that can be
// set all the same: a machine may come with one, and a change from it can be taken back. Usual is what it is unless
// somebody changes it, where that is the same on every machine.
type Level struct {
	Name  string
	Unit  Unit
	Min   float64
	Max   float64
	Step  float64
	Also  []float64
	Usual *float64
	On    Source
	Read  func(*Host) (float64, error)
	Write func(*Host, float64) error
	Trial Trial
	Keep  Changes
}

// Text is text that can change, such as the hostname. Check says what is wrong with a new one, and Form is how the
// machine writes it, if that can differ from what was typed.
type Text struct {
	Name  string
	On    Source
	Read  func(*Host) (string, error)
	Check func(string) error
	Form  func(*Host, string) string
	Write func(*Host, string) error
	Keep  Changes
	// Without is what it says where there is none of it, or where it is off, for which Read returns "". A client goes
	// by this, and needn't know the word.
	Without string
	// Folder is that it says where a folder is. While there is none, it has a second value: see Nearest.
	Folder bool
}

// Nearest is the key of the nearest folder that is there, of a Text that names one that isn't. A dialog to choose
// another starts from it.
const Nearest = "nearest"

// Trial marks a change that could leave the screen, the keyboard or the mouse unusable. It is taken back
// after TrialTime unless somebody says to keep it.
type Trial bool

// Fact is text that doesn't change while the machine runs, such as its model. It is read once
// each time somebody starts watching, and has no history.
type Fact struct {
	Name    string
	Read    func(*Host) (string, error)
	Without string // as of Text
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
	// Within is how long Read may take when it asks something slow, such as a package server.
	Within time.Duration
	// Follows is a path that changes along with the table. While somebody watches, a change there
	// has it read again before its time.
	Follows string
}

// Row is one item of a Table by column name.
type Row map[string]any

// Text, Number and Flag are what is in a column, or empty where nothing is.
func (r Row) Text(column string) string    { v, _ := r[column].(string); return v }
func (r Row) Number(column string) float64 { v, _ := r[column].(float64); return v }
func (r Row) Flag(column string) bool      { v, _ := r[column].(bool); return v }

// With is a copy with something else in one column.
func (r Row) With(column string, value any) Row {
	out := maps.Clone(r)
	out[column] = value
	return out
}

// Column is made with NumberColumn, FlagColumn, TextColumn, ListColumn or OptionsColumn.
type Column struct {
	Name         string
	MayBeMissing bool
	unit         Unit
	holds        holds
}

// These are the columns of a Table, by what they hold: a float64, a bool, a string, a []string and an []Option. An
// Action takes only the first three.
func NumberColumn(name string, unit Unit) Column { return Column{Name: name, unit: unit} }
func FlagColumn(name string) Column              { return Column{Name: name, holds: flag} }
func TextColumn(name string) Column              { return Column{Name: name, holds: text} }
func ListColumn(name string) Column              { return Column{Name: name, holds: list} }
func OptionsColumn(name string) Column           { return Column{Name: name, holds: options} }

// Optional marks a column that some rows leave out.
func (c Column) Optional() Column { c.MayBeMissing = true; return c }

// Holds is "number", "flag", "text", "list" or "options".
func (c Column) Holds() string { return c.holds.String() }

func (t Timeseries) metric() Metric {
	return Metric{Name: t.Name, Kind: KindTimeseries, Unit: t.Unit, When: Every(t.Every), Read: t.Read, Keep: t.Keep}
}

func (t Toggle) metric() Metric {
	return Metric{
		Name: t.Name, Kind: KindToggle, When: t.On, Read: single(t.Read), Write: writer(t.Write), Trial: t.Trial,
		Keep: t.Keep.keep(),
	}
}

func (c Choice) metric() Metric {
	return Metric{
		Name: c.Name, Kind: KindChoice, Options: c.Options, Others: c.Others, Find: c.Find, Called: c.Called, When: c.On,
		Read: choosing(c), Write: writer(c.Write), Trial: c.Trial, Keep: c.Keep.keep(),
	}
}

func (l Level) metric() Metric {
	if l.Step == 0 {
		l.Step = 1
	}
	return Metric{
		Name: l.Name, Kind: KindLevel, Unit: l.Unit, Min: l.Min, Max: l.Max, Step: l.Step, Also: l.Also, Usual: l.Usual, When: l.On,
		Read: single(l.Read), Write: writer(l.Write), Trial: l.Trial, Keep: l.Keep.keep(),
	}
}

func (t Text) metric() Metric {
	read := single(worded(t.Read, t.Without))
	if t.Folder {
		read = located(worded(t.Read, t.Without))
	}
	return Metric{
		Name: t.Name, Kind: KindText, When: t.On, Read: read, Without: t.Without, Folder: t.Folder, Write: writer(t.Write), Check: t.Check,
		Form: t.Form, Keep: t.Keep.keep(),
	}
}

func writer[T any](write func(*Host, T) error) func(*Host, any) error {
	if write == nil {
		return nil
	}
	return func(h *Host, v any) error { return write(h, v.(T)) }
}

// located reads where a folder is.
func located(read func(*Host) (string, error)) Reader {
	if read == nil {
		return Reader{}
	}
	return Reader{start: func() sampler {
		return func(h *Host) (sample, error) {
			folder, err := read(h)
			return sample{values: h.whereabouts(folder)}, err
		}
	}}
}

// whereabouts is a folder, with the nearest one while it isn't there.
func (h *Host) whereabouts(folder string) Values {
	near := folder
	for path.IsAbs(near) && near != "/" && !h.IsFolder(near) {
		near = path.Dir(near)
	}
	if near == folder {
		return Values{"": folder}
	}
	return Values{"": folder, Nearest: near}
}

func (f Fact) metric() Metric {
	return Metric{Name: f.Name, Kind: KindFact, Read: single(worded(f.Read, f.Without)), Without: f.Without}
}

// worded reads a text, and says so where there is none.
func worded(read func(*Host) (string, error), without string) func(*Host) (string, error) {
	if read == nil || without == "" {
		return read
	}
	return func(h *Host) (string, error) {
		text, err := read(h)
		return cmp.Or(text, without), err
	}
}

func (t Table) metric() Metric {
	return Metric{
		Name: t.Name, Kind: KindTable, Columns: t.Columns, Key: t.Key, When: t.On, Read: tabled(t.Read),
		Within: t.Within, Follows: t.Follows, Keep: LatestOnly(),
	}
}
