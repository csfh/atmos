// Package protocol is what atmosd and its clients say to each other.
package protocol

// Version is that of the release, set as it is built.
var Version = "dev"

// PictureLimit is the size of the largest picture that clients are sent.
const PictureLimit = 5 << 20

type Error struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	// About is which of the things that were given is wrong, by its name, or "value" for that of a setting. It is left
	// out where none of them is.
	About string `json:"about,omitempty"`
}

type Answer struct {
	ID     any    `json:"id,omitempty"`
	OK     bool   `json:"ok"`
	Result any    `json:"result"`
	Error  *Error `json:"error,omitempty"`
}

type Event struct {
	Event  string `json:"event"`
	Result any    `json:"result"`
}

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

func OK(id, result any) Answer { return Answer{ID: id, OK: true, Result: result} }

func Err(id any, code, message string) Answer {
	return Answer{ID: id, Error: &Error{Code: code, Message: message}}
}
