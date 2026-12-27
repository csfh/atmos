package entering

import "github.com/csfh/atmos/backend/internal/view"

// argsOf are the arguments of a call, whether they were made in Go or came from JSON.
func argsOf(c view.Call) view.Args {
	switch v := c.Value.(type) {
	case view.Args:
		return v
	case map[string]any:
		return v
	}
	return nil
}

// argText is the text of an argument, or "" if it has none or isn't text.
func argText(c view.Call, name string) string {
	text, _ := argsOf(c)[name].(string)
	return text
}
