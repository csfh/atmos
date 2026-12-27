package rustgen

import (
	"cmp"
	"reflect"
	"slices"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// sent is what atmosd sends of what there is to show. All that these are made of comes along with them.
var sent = []reflect.Type{
	reflect.TypeFor[view.Update](),
	reflect.TypeFor[view.Frame](),
	reflect.TypeFor[view.Outcome](),
	reflect.TypeFor[view.Found](),
	reflect.TypeFor[view.Options](),
	reflect.TypeFor[view.Sought](),
	reflect.TypeFor[view.Plot](),
	reflect.TypeFor[entering.Result](),
	reflect.TypeFor[drawings.Busy](),
	reflect.TypeFor[drawings.Device](),
	reflect.TypeFor[drawings.Gallery](),
	reflect.TypeFor[drawings.Ground](),
	reflect.TypeFor[drawings.Moved](),
	reflect.TypeFor[drawings.InMemory](),
	reflect.TypeFor[drawings.Screen](),
	reflect.TypeFor[drawings.Swatches](),
	reflect.TypeFor[drawings.Tile](),
	reflect.TypeFor[drawings.Vital](),
	reflect.TypeFor[pages.Wellness](),
}

// kinds are the values of what is a word on the wire and one of a few things in the window.
var kinds = map[reflect.Type][]string{
	reflect.TypeFor[view.Kind](): {
		string(view.Setting), string(view.Reading), string(view.Press), string(view.List), string(view.Link),
		string(view.Note), string(view.Chart), string(view.Drawing),
	},
}

// called are the types that Rust has another of by the same name.
var called = map[reflect.Type]string{
	reflect.TypeFor[metric.Option]():   "Offered",
	reflect.TypeFor[entering.Result](): "Checked",
}

// nameOf is what the window calls a type.
func nameOf(t reflect.Type) string { return cmp.Or(called[t], t.Name()) }

// viewSource is the shape of all that atmosd sends to be shown.
func viewSource() string {
	var f file
	f.put("//! What atmosd sends to be shown: pages, the rows of lists, what is in drawings, and what is around the pages.")
	f.put("//! What each part is for is said where it comes from.")
	f.put("")
	f.put("// Generated from backend/internal/view and backend/internal/drawings by `just build`. Do not edit.")
	f.put("")
	f.put("use std::collections::BTreeMap;")
	f.put("")
	f.put("use serde::{Deserialize, Serialize};")
	f.put("use serde_json::Value as Json;")
	f.put("")
	f.put("use super::or_none;")
	for _, t := range reached(sent) {
		if words, ok := kinds[t]; ok {
			f.words(t, words)
		} else {
			f.shape(t)
		}
	}
	return f.String()
}

// words writes a type that is one of a few words.
func (f *file) words(t reflect.Type, words []string) {
	f.put("")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]")
	f.put("#[serde(rename_all = \"lowercase\")]")
	f.put("pub enum %s {", nameOf(t))
	f.put("    #[default]")
	for _, word := range words {
		f.put("    %s,", camel(word))
	}
	f.put("}")
}

// shape writes a type with fields.
func (f *file) shape(t reflect.Type) {
	f.put("")
	f.put("#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]")
	f.put("#[serde(default)]")
	f.put("pub struct %s {", nameOf(t))
	for _, field := range fields(t) {
		name, _, _ := strings.Cut(field.Tag.Get("json"), ",")
		if name == "for" {
			f.put("    #[serde(rename = \"for\")]")
			name = "stands_for"
		}
		// Go says null for a list that has nothing in it.
		if kind := field.Type.Kind(); kind == reflect.Slice || kind == reflect.Map {
			f.put("    #[serde(deserialize_with = \"or_none\")]")
		}
		f.put("    pub %s: %s,", name, rust(field.Type, t))
	}
	f.put("}")
}

// fields are those that are sent. Those of a type within it are as if they were its own.
func fields(t reflect.Type) []reflect.StructField {
	return slices.DeleteFunc(reflect.VisibleFields(t), func(field reflect.StructField) bool {
		return field.Anonymous || field.Tag.Get("json") == "-"
	})
}

// rust is what the window calls a type that is within another.
func rust(t, within reflect.Type) string {
	switch t.Kind() {
	case reflect.String:
		if _, ok := kinds[t]; ok {
			return nameOf(t)
		}
		return "String"
	case reflect.Bool:
		return "bool"
	case reflect.Int, reflect.Int64:
		return "i64"
	case reflect.Float64:
		return "f64"
	case reflect.Pointer:
		if t.Elem() == within {
			return "Option<Box<" + rust(t.Elem(), within) + ">>"
		}
		return "Option<" + rust(t.Elem(), within) + ">"
	case reflect.Slice:
		return "Vec<" + rust(t.Elem(), within) + ">"
	case reflect.Array:
		return "[" + rust(t.Elem(), within) + "; " + strconv.Itoa(t.Len()) + "]"
	case reflect.Map:
		if t.Elem().Kind() == reflect.Interface {
			return "BTreeMap<String, Json>"
		}
		return "BTreeMap<String, " + rust(t.Elem(), within) + ">"
	case reflect.Interface:
		return "Json"
	}
	return nameOf(t)
}

// reached are these types and all that they are made of, by name.
func reached(from []reflect.Type) []reflect.Type {
	var all []reflect.Type
	var add func(t reflect.Type)
	add = func(t reflect.Type) {
		switch t.Kind() {
		case reflect.Pointer, reflect.Slice, reflect.Array, reflect.Map:
			add(t.Elem())
			return
		case reflect.Struct:
		default:
			if _, ok := kinds[t]; !ok {
				return
			}
		}
		if slices.Contains(all, t) {
			return
		}
		all = append(all, t)
		if t.Kind() == reflect.Struct {
			for _, field := range fields(t) {
				add(field.Type)
			}
		}
	}
	for _, t := range from {
		add(t)
	}
	slices.SortFunc(all, func(a, b reflect.Type) int { return strings.Compare(nameOf(a), nameOf(b)) })
	return all
}
