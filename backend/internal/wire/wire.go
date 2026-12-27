// Package wire is how atmosd and its windows write messages to each other: CBOR, a compact binary
// form of what JSON can say, each message after its length in four bytes. Field names come from
// the same tags as JSON, so `atmosd talk` can show the messages as text.
package wire

import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"reflect"

	"github.com/fxamacker/cbor/v2"
)

// Limit is the longest message. A longer one means that the other side speaks something else.
const Limit = 16 << 20

// ErrForeign is for what can't be a message, however the rest of it goes on.
var ErrForeign = errors.New("that is not a message for atmosd")

var (
	encoding = must(cbor.EncOptions{ShortestFloat: cbor.ShortestFloat16}.EncMode())
	decoding = must(cbor.DecOptions{DefaultMapType: reflect.TypeFor[map[string]any]()}.DecMode())
)

func must[T any](v T, err error) T {
	if err != nil {
		panic(err)
	}
	return v
}

// Encode returns a whole message, length and all.
func Encode(v any) ([]byte, error) {
	body, err := encoding.Marshal(v)
	if err != nil {
		return nil, err
	}
	if len(body) > Limit {
		return nil, fmt.Errorf("a message of %d bytes is too long", len(body))
	}
	return append(binary.BigEndian.AppendUint32(nil, uint32(len(body))), body...), nil
}

// Read returns the next message's body. It ends with io.EOF between messages.
func Read(r io.Reader) ([]byte, error) {
	var head [4]byte
	if _, err := io.ReadFull(r, head[:]); err != nil {
		return nil, err
	}
	length := binary.BigEndian.Uint32(head[:])
	if length > Limit {
		return nil, ErrForeign
	}
	body := make([]byte, length)
	_, err := io.ReadFull(r, body)
	return body, err
}

// Decode reads what Read gave.
func Decode(body []byte, into any) error { return decoding.Unmarshal(body, into) }

// Plain gives a decoded value the types that JSON has, so every number is a float64.
func Plain(v any) any {
	switch v := v.(type) {
	case uint64:
		return float64(v)
	case int64:
		return float64(v)
	case []any:
		for i := range v {
			v[i] = Plain(v[i])
		}
	case map[string]any:
		for name := range v {
			v[name] = Plain(v[name])
		}
	}
	return v
}

// JSON decodes one JSON value to encode as a message. Whole numbers stay whole, as fields that
// count or tell the time need.
func JSON(from *json.Decoder) (any, error) {
	from.UseNumber()
	var v any
	err := from.Decode(&v)
	return numbers(v), err
}

func numbers(v any) any {
	switch v := v.(type) {
	case json.Number:
		if whole, err := v.Int64(); err == nil {
			return whole
		}
		number, _ := v.Float64()
		return number
	case []any:
		for i := range v {
			v[i] = numbers(v[i])
		}
	case map[string]any:
		for name := range v {
			v[name] = numbers(v[name])
		}
	}
	return v
}
