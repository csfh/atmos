package standin

import "encoding/json"

// read is what a request's value is as the type that it is for, which is how JSON has it.
func read(value any, into any) error {
	text, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return json.Unmarshal(text, into)
}
