// Package protocol is what atmosd and its clients say to each other.
package protocol

// Version is that of the release, set as it is built.
var Version = "dev"

// PictureLimit is the size of the largest picture that clients are sent.
const PictureLimit = 5 << 20

// Error is why something that was asked for was refused.
type Error struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	// Says is that message as a sentence of its own, for who shows it where it happened.
	Says string `json:"says,omitempty"`
	// About is which of the things that were given is wrong, by its name, or "value" for that of a setting. It is left
	// out where none of them is.
	About string `json:"about,omitempty"`
}

// Answer is what a Request gets, with the ID that it had.
type Answer struct {
	ID     any    `json:"id,omitempty"`
	OK     bool   `json:"ok"`
	Result any    `json:"result"`
	Error  *Error `json:"error,omitempty"`
}

// Event is what atmosd says without being asked, such as a new reading of what a client follows.
type Event struct {
	Event  string `json:"event"`
	Result any    `json:"result"`
}

// Request is what a client asks for. Op says what, and which of the others it takes.
type Request struct {
	ID any    `json:"id,omitempty"`
	Op string `json:"op"`
	// Key is the setting, the action or the change that it is about.
	Key    string   `json:"key,omitempty"`
	Value  any      `json:"value,omitempty"`
	Names  []string `json:"names,omitempty"`
	Since  int64    `json:"since,omitempty"`
	Until  int64    `json:"until,omitempty"`
	Points int      `json:"points,omitempty"`
}

// OK is the answer to what went well.
func OK(id, result any) Answer { return Answer{ID: id, OK: true, Result: result} }

// Err is the answer to what was refused.
func Err(id any, code, message string) Answer {
	return Answer{ID: id, Error: &Error{Code: code, Message: message}}
}
