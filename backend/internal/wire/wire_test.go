package wire

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"reflect"
	"testing"
)

type message struct {
	Name  string         `json:"name"`
	At    int64          `json:"at,omitempty"`
	Rows  []any          `json:"rows,omitzero"`
	Value map[string]any `json:"value,omitempty"`
}

// A message says the same as its JSON would, missing fields and empty lists included.
func TestAMessageSaysWhatItsJSONWould(t *testing.T) {
	for _, m := range []message{
		{Name: "a"},
		{Name: "ü", At: 1797975146798, Rows: []any{}},
		{Rows: []any{map[string]any{"on": true, "n": 0.1, "whole": 3.0, "none": nil}}, Value: map[string]any{"": -4.5}},
	} {
		framed, err := Encode(m)
		if err != nil {
			t.Fatal(err)
		}
		body, err := Read(bytes.NewReader(framed))
		if err != nil {
			t.Fatal(err)
		}
		var got, want any
		if err := Decode(body, &got); err != nil {
			t.Fatal(err)
		}
		text, _ := json.Marshal(m)
		if err := json.Unmarshal(text, &want); err != nil {
			t.Fatal(err)
		}
		if got = Plain(got); !reflect.DeepEqual(got, want) {
			t.Errorf("got %v, want %v", got, want)
		}
	}
}

func TestReadStopsAtWhatIsNotAMessage(t *testing.T) {
	if _, err := Read(bytes.NewReader([]byte(`{"op":"version"}`))); !errors.Is(err, ErrForeign) {
		t.Errorf("JSON gave %v", err)
	}
	if _, err := Read(bytes.NewReader(nil)); !errors.Is(err, io.EOF) {
		t.Errorf("the end gave %v", err)
	}
	if _, err := Read(bytes.NewReader([]byte{0, 0, 0, 9, 1})); !errors.Is(err, io.ErrUnexpectedEOF) {
		t.Errorf("half a message gave %v", err)
	}
}
