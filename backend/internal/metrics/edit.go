package metrics

import (
	"bytes"
	"encoding/json"
	"errors"
	"strings"
)

// withJSON sets the value at the end of these keys and leaves all else of the text as whoever wrote it did: the
// order, the spacing, and the numbers. Objects that aren't there are added. A nil value takes the key away.
func withJSON(text string, value any, keys ...string) (string, error) {
	if err := json.Unmarshal([]byte(text), &map[string]json.RawMessage{}); err != nil {
		return "", err
	}
	start := len(text) - len(strings.TrimLeft(text, jsonSpace))
	if text[start] != '{' {
		return "", errors.New("it holds no settings")
	}
	return withMember(text, start, 0, value, keys)
}

const jsonSpace = " \t\r\n"

// member is where a key and its value are in a text.
type member struct{ key, value, end int }

// members finds what is in the object that starts here, and where that ends. The text is known to be valid.
func members(text string, start int) (all []member, names []string, end int, err error) {
	past := func(at int, also string) int {
		return at + len(text[at:]) - len(strings.TrimLeft(text[at:], jsonSpace+also))
	}
	next := func(at int, into any) (int, error) {
		d := json.NewDecoder(strings.NewReader(text[at:]))
		err := d.Decode(into)
		return at + int(d.InputOffset()), err
	}
	at := past(start+1, "")
	for text[at] != '}' {
		var name string
		var value json.RawMessage
		m := member{key: at}
		if at, err = next(at, &name); err != nil {
			return nil, nil, 0, err
		}
		m.value = past(at, ":")
		if _, err = next(m.value, &value); err != nil {
			return nil, nil, 0, err
		}
		m.end = m.value + len(value)
		all, names = append(all, m), append(names, name)
		at = past(m.end, ",")
	}
	return all, names, at + 1, nil
}

func withMember(text string, start, depth int, value any, keys []string) (string, error) {
	all, names, end, err := members(text, start)
	if err != nil {
		return "", err
	}
	at := -1
	for i, name := range names { // of two with the same name the last one counts
		if name == keys[0] {
			at = i
		}
	}
	if at >= 0 && len(keys) > 1 && text[all[at].value] == '{' {
		return withMember(text, all[at].value, depth+1, value, keys[1:])
	}
	if value == nil {
		if at < 0 || len(keys) > 1 {
			return text, nil
		}
		return withoutMember(text, start, end, all, at), nil
	}
	for i := len(keys) - 1; i > 0; i-- {
		value = map[string]any{keys[i]: value}
	}
	// What is on one line stays there. Of an empty object only the rest of the text can tell.
	lines := strings.Contains(text[start:end], "\n")
	if len(all) == 0 {
		lines = strings.Contains(strings.TrimSpace(text), "\n")
	}
	unit := indentOf(text)
	outer := strings.Repeat(unit, depth)
	inner := outer + unit
	if !lines {
		unit = ""
	}
	code, err := jsonCode(value, inner, unit)
	if err != nil {
		return "", err
	}
	if at >= 0 {
		return text[:all[at].value] + code + text[all[at].end:], nil
	}
	name, err := jsonCode(keys[0], "", "")
	if err != nil {
		return "", err
	}
	code = name + ": " + code
	switch {
	case len(all) == 0 && lines:
		return text[:start] + "{\n" + inner + code + "\n" + outer + "}" + text[end:], nil
	case len(all) == 0:
		return text[:start] + "{" + code + "}" + text[end:], nil
	}
	last, between := all[len(all)-1], ", "
	if lines {
		between = ",\n" + inner
	}
	return text[:last.end] + between + code + text[last.end:], nil
}

// withoutMember takes one out of the object that goes from start to end, with the comma that it needed.
func withoutMember(text string, start, end int, all []member, at int) string {
	switch {
	case at+1 < len(all):
		return text[:all[at].key] + text[all[at+1].key:]
	case at > 0:
		return text[:all[at-1].end] + text[all[at].end:]
	}
	return text[:start] + "{}" + text[end:]
}

// indentOf is how far the second line of a text is indented, or two spaces if it isn't.
func indentOf(text string) string {
	_, second, _ := strings.Cut(text, "\n")
	if n := len(second) - len(strings.TrimLeft(second, " \t")); n > 0 {
		return second[:n]
	}
	return "  "
}

func jsonCode(value any, prefix, indent string) (string, error) {
	var out bytes.Buffer
	write := json.NewEncoder(&out)
	write.SetEscapeHTML(false)
	if indent != "" {
		write.SetIndent(prefix, indent)
	}
	err := write.Encode(value)
	return strings.TrimSpace(out.String()), err
}
