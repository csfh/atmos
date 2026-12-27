package view

// Item is one thing on a page as it is now. Which of the others it has goes by its kind, and by what its setting is.
type Item struct {
	Kind Kind `json:"kind"`
	// Key tells it apart on its page.
	Key   string `json:"key"`
	Label string `json:"label,omitempty"`
	// Hint is what it is for, or why that is of no use for now.
	Hint string `json:"hint,omitempty"`
	// Reading is one that nothing is known of yet.
	Reading bool `json:"reading,omitempty"`
	// Soon is the control that a setting will have once it is read: "switch", "pick", "slide", or "time" for a slider
	// that says up to hours, or "folder" for one with its path below its name. It is empty for one that only shows
	// something.
	Soon string `json:"soon,omitempty"`
	// Absent is one that can't be shown. Its value or its hint says why.
	Absent bool `json:"absent,omitempty"`
	// Value is what is read, in words. What a control sets says it itself.
	Value string `json:"value,omitempty"`
	// Meter shows how full that is.
	Meter *Meter `json:"meter,omitempty"`
	// Whole is a value that can be long, such as a path, and needs the whole width of its row.
	Whole bool `json:"whole,omitempty"`
	// Picture is the file of one that stands in place of the value, or empty while there is none.
	Picture *string `json:"picture,omitempty"`
	// Copies is what is of use elsewhere, and Copying what copying that is called.
	Copies  string `json:"copies,omitempty"`
	Copying string `json:"copying,omitempty"`
	// Alert is one that needs attention.
	Alert bool `json:"alert,omitempty"`
	// Waits is one that can't be changed until something else is.
	Waits   bool     `json:"waits,omitempty"`
	Switch  *Switch  `json:"switch,omitempty"`
	Slide   *Slide   `json:"slide,omitempty"`
	Pick    *Pick    `json:"pick,omitempty"`
	Buttons []Button `json:"buttons,omitempty"`
	// Count is how much there is for a button to do, and Leads where that is.
	Count string `json:"count,omitempty"`
	// Leads is where a link or a count goes.
	Leads *Place `json:"leads,omitempty"`
	// For are the keys of the items that this one stands for: several that a machine lacks have a single line.
	For []string `json:"for,omitempty"`
	// List and Rows are those of a list.
	List *Listed `json:"list,omitempty"`
	Rows []Entry `json:"rows,omitempty"`
	// Remark is what there is to say of a list besides its rows, such as why it couldn't be read.
	Remark string `json:"remark,omitempty"`
	// Drawing is what is drawn, and Of what is shown in it.
	Drawing string `json:"drawing,omitempty"`
	Of      any    `json:"of,omitempty"`
	// Metric is what a chart is of.
	Metric string `json:"metric,omitempty"`
}
