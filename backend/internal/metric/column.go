package metric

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

func FlagColumn(name string) Column { return Column{Name: name, holds: flag} }

func TextColumn(name string) Column { return Column{Name: name, holds: text} }

func ListColumn(name string) Column { return Column{Name: name, holds: list} }

func OptionsColumn(name string) Column { return Column{Name: name, holds: options} }

// Optional marks a column that some rows leave out.
func (c Column) Optional() Column { c.MayBeMissing = true; return c }

// Holds is "number", "flag", "text", "list" or "options".
func (c Column) Holds() string { return c.holds.String() }
