package metric

import (
	"slices"
	"strconv"
)

// listed is how many of them are in the list.
const listed = 100

// Journal lists the changes made through atmosd, latest first.
func (h *Host) Journal() ([]Row, error) {
	if h.engine == nil {
		return nil, nil
	}
	j := &h.engine.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	undo, redo := j.next(false), j.next(true)
	rows := []Row{}
	for _, c := range slices.Backward(j.all) {
		if len(rows) == listed {
			break
		}
		next := ""
		switch c {
		case undo:
			next = "undo"
		case redo:
			next = "redo"
		}
		rows = append(rows, j.row(c, next))
	}
	return rows, nil
}

// row says what was changed.
func (c *made) row() Row {
	row := Row{"at": float64(c.At), "name": c.Name}
	words := Words{c.What, c.WasCalled, c.NowCalled}
	if between := actions[c.Name].Between; between != nil && c.Was != nil && c.Now != nil {
		words = between(*c.Was, *c.Now, words)
	}
	for column, text := range map[string]string{
		"of": c.Of, "of_called": c.OfCalled, "what": words.What, "item": c.Item, "was_called": words.Was, "now_called": words.Now,
	} {
		if text != "" {
			row[column] = text
		}
	}
	for column, text := range map[string]*string{"was": c.Was, "now": c.Now} {
		if text != nil {
			row[column] = *text
		}
	}
	return row
}

// told is the row of one change.
func (j *journal) told(c *made) Row {
	switch c {
	case j.next(false):
		return j.row(c, "undo")
	case j.next(true):
		return j.row(c, "redo")
	}
	return j.row(c, "")
}

// row is a change for a client. next is what it is the next one for: "undo", "redo", or "".
func (j *journal) row(c *made, next string) Row {
	row := c.row()
	row["id"] = strconv.FormatInt(c.id, 10)
	if c.Settings != nil {
		row["settings"] = c.Settings
	}
	if next != "" {
		row["next"] = next
	}
	for column, on := range map[string]bool{"undone": c.Undone, "undo": j.can(c, false) == nil, "redo": j.can(c, true) == nil} {
		if on {
			row[column] = true
		}
	}
	if c.Until != 0 {
		row["until"] = float64(c.Until)
	}
	return row
}
