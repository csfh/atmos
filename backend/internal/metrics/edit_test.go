package metrics

import (
	"encoding/json"
	"reflect"
	"testing"
)

// Of somebody's own files only what is set changes, down to the spacing and the notes.
func TestOnlyTheValueChanges(t *testing.T) {
	const tabs = "{\n\t\"z\": {\n\t\t\"one\": 1.50,\n\t\t\"two\": [1,2]\n\t},\n\t\"a\": \"<b>\",\n\t\"n\": {}\n}\n"
	for _, c := range []struct {
		text  string
		value any
		keys  []string
		want  string
	}{
		{tabs, 2, []string{"z", "one"}, "{\n\t\"z\": {\n\t\t\"one\": 2,\n\t\t\"two\": [1,2]\n\t},\n\t\"a\": \"<b>\",\n\t\"n\": {}\n}\n"},
		{tabs, "<&>", []string{"z", "new"}, "{\n\t\"z\": {\n\t\t\"one\": 1.50,\n\t\t\"two\": [1,2],\n\t\t\"new\": \"<&>\"\n\t},\n\t\"a\": \"<b>\",\n\t\"n\": {}\n}\n"},
		{tabs, 3, []string{"n", "in"}, "{\n\t\"z\": {\n\t\t\"one\": 1.50,\n\t\t\"two\": [1,2]\n\t},\n\t\"a\": \"<b>\",\n\t\"n\": {\n\t\t\"in\": 3\n\t}\n}\n"},
		{tabs, 3, []string{"a", "in"}, "{\n\t\"z\": {\n\t\t\"one\": 1.50,\n\t\t\"two\": [1,2]\n\t},\n\t\"a\": {\n\t\t\"in\": 3\n\t},\n\t\"n\": {}\n}\n"},
		{tabs, nil, []string{"z"}, "{\n\t\"a\": \"<b>\",\n\t\"n\": {}\n}\n"},
		{tabs, nil, []string{"n"}, "{\n\t\"z\": {\n\t\t\"one\": 1.50,\n\t\t\"two\": [1,2]\n\t},\n\t\"a\": \"<b>\"\n}\n"},
		{tabs, nil, []string{"z", "none"}, tabs},
		{`{"a": 1}`, nil, []string{"a"}, `{}`},
		{`{"a":1 , "b" : {"c":2} }`, true, []string{"b", "d"}, `{"a":1 , "b" : {"c":2, "d": true} }`},
		{`{"a": 1, "a": 2}`, 3, []string{"a"}, `{"a": 1, "a": 3}`},
		{`{"a \" b": 1, "é": 2}`, 3, []string{"é"}, `{"a \" b": 1, "é": 3}`},
		{` {} `, 1, []string{"a", "b"}, ` {"a": {"b":1}} `},
		{"{\n}\n", 1, []string{"a", "b"}, "{\n  \"a\": {\n    \"b\": 1\n  }\n}\n"},
	} {
		got, err := withJSON(c.text, c.value, c.keys...)
		if err != nil || got != c.want {
			t.Errorf("%v to %v: %v\n%s\nnot\n%s", c.keys, c.value, err, got, c.want)
			continue
		}
		// Whoever reads it finds the value there, and may set it again without a change.
		var read any
		if err := json.Unmarshal([]byte(got), &read); err != nil {
			t.Errorf("%v: %v", c.keys, err)
		}
		for _, key := range c.keys {
			in, _ := read.(map[string]any)
			read = in[key]
		}
		code, _ := json.Marshal(c.value)
		var want any
		_ = json.Unmarshal(code, &want)
		if !reflect.DeepEqual(read, want) {
			t.Errorf("%v reads %v, not %v", c.keys, read, want)
		}
		if again, _ := withJSON(got, c.value, c.keys...); again != got {
			t.Errorf("%v again: %s", c.keys, again)
		}
	}
	for _, wrong := range []string{"", "null", "[1]", "{", `{"a": 1,}`, "{} {}", "// a\n{}"} {
		if got, err := withJSON(wrong, 1, "a"); err == nil {
			t.Errorf("%q gave %q", wrong, got)
		}
	}
	for had, want := range map[string]string{
		"[bar]\nsize = 34 # wide\n":             "[bar]\nsize = 40 # wide\n",
		"[bar]\n  size=34\t #wide\nother = 1\n": "[bar]\n  size=40\t #wide\nother = 1\n",
		"[bar]\nsize = 34\n":                    "[bar]\nsize = 40\n",
		"[a]\nsize = 1 # a\n":                   "[a]\nsize = 1 # a\n\n[bar]\nsize = 40\n",
	} {
		if got := withTomlValue(had, "bar", "size", "40"); got != want {
			t.Errorf("%q became %q, not %q", had, got, want)
		}
	}
}
