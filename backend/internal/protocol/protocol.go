package protocol

const Version = "0.4.0-go"

type Platform struct {
	ID         string `json:"id"`
	Compositor string `json:"compositor"`
	Family     string `json:"family"`
}

type Error struct {
	Code    string  `json:"code"`
	Message string  `json:"message"`
	Context *string `json:"context"`
}

type Envelope struct {
	ID       any      `json:"id,omitempty"`
	OK       bool     `json:"ok"`
	Version  string   `json:"version"`
	Platform Platform `json:"platform"`
	Result   any      `json:"result"`
	Error    *Error   `json:"error,omitempty"`
}

type Event struct {
	Event  string `json:"event"`
	Result any    `json:"result"`
}

type Request struct {
	ID      any            `json:"id,omitempty"`
	Op      string         `json:"op"`
	Group   string         `json:"group,omitempty"`
	Key     string         `json:"key,omitempty"`
	Value   any            `json:"value,omitempty"`
	Kind    string         `json:"kind,omitempty"`
	Paths   []string       `json:"paths,omitempty"`
	Topics  map[string]any `json:"topics,omitempty"`
	Chrome  bool           `json:"chrome,omitempty"`
	Content string         `json:"content,omitempty"`
	Names   []string       `json:"names,omitempty"`
	Since   int64          `json:"since,omitempty"`
	Until   int64          `json:"until,omitempty"`
	Points  int            `json:"points,omitempty"`
}

func DefaultPlatform(backend string) Platform {
	if backend == "omarchy" {
		return Platform{ID: "omarchy", Compositor: "hyprland", Family: "linux"}
	}
	return Platform{ID: "plain", Compositor: "none", Family: "portable"}
}

func OK(id any, platform Platform, result any) Envelope {
	return Envelope{
		ID:       id,
		OK:       true,
		Version:  Version,
		Platform: platform,
		Result:   result,
	}
}

func Err(id any, platform Platform, code, message string, ctx *string) Envelope {
	return Envelope{
		ID:       id,
		OK:       false,
		Version:  Version,
		Platform: platform,
		Result:   nil,
		Error:    &Error{Code: code, Message: message, Context: ctx},
	}
}
