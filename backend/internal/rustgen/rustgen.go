// Package rustgen writes the window's side of the metric definitions, so a name or unit can't
// differ between the two.
package rustgen

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/metrics"
)

// Path is where the file goes, from the backend directory.
const Path = "../crates/metrics/src/generated.rs"

// Source is the file: every metric and action as the window knows them.
func Source() string {
	all, actions := metric.All(), metric.Actions()
	var f file
	f.put("// Generated from backend/internal/metrics by `just build`. Do not edit.")
	f.put("")
	f.put("use std::time::Duration;")
	f.put("")
	f.put("use serde::Deserialize;")
	f.put("")
	f.put("use super::{Offered, Row};")
	f.put("")
	f.put("/// Which definitions this was generated from. atmosd says its own when a window connects.")
	f.put("pub const CATALOGUE: &str = %q;", metric.Fingerprint(all))
	f.put("")
	f.put("/// What the name of a variable has in it whose value atmosd never tells.")
	f.put("pub const SECRET_WITHIN: &[&str] = &[%s];", quoted(metrics.SecretWithin))
	f.put("")
	f.put("/// What the name of one ends with.")
	f.put("pub const SECRET_LAST: &[&str] = &[%s];", quoted(metrics.SecretLast))
	f.metrics(all)
	f.kinds()
	f.units()
	f.aboutMetrics(all)
	f.actions(actions)
	f.aboutActions(actions)
	for _, m := range all {
		if m.Kind == metric.KindTable {
			f.row(m)
		}
	}
	return f.String()
}

// file is the Rust that is written so far.
type file struct{ strings.Builder }

func (f *file) put(format string, args ...any) { fmt.Fprintf(f, format+"\n", args...) }

func (f *file) metrics(all []metric.Metric) {
	f.put("")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]")
	f.put("pub enum Metric {")
	for _, m := range all {
		f.put("    /// `%s`, a %s", m.Name, m.Kind)
		f.put("    %s,", camel(m.Name))
	}
	f.put("}")
}

func (f *file) kinds() {
	f.put("")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]")
	f.put("pub enum Kind {")
	for _, k := range []metric.Kind{
		metric.KindTimeseries, metric.KindToggle, metric.KindChoice, metric.KindLevel, metric.KindText, metric.KindFact, metric.KindTable,
	} {
		f.put("    %s,", camel(string(k)))
	}
	f.put("}")
}

func (f *file) units() {
	f.put("")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]")
	f.put("pub enum Unit {")
	for _, u := range metric.Units() {
		f.put("    %s,", camel(u.String()))
	}
	f.put("}")
}

// aboutMetrics writes what is known of each before anything was read.
func (f *file) aboutMetrics(all []metric.Metric) {
	f.put("")
	f.put("impl Metric {")
	f.put("    pub const ALL: &'static [Metric] = &[")
	for _, m := range all {
		f.put("        Metric::%s,", camel(m.Name))
	}
	f.put("    ];")
	f.each(all, "name", "&'static str", func(m metric.Metric) string { return strconv.Quote(m.Name) })
	f.each(all, "kind", "Kind", func(m metric.Metric) string { return "Kind::" + camel(string(m.Kind)) })
	f.which(all, "Whether Atmos can change it.", "writable", func(m metric.Metric) bool { return m.Write != nil })
	f.which(all, "Whether a change to it is taken back unless somebody keeps it.", "on_trial", func(m metric.Metric) bool { return bool(m.Trial) })
	f.which(all, "Whether its text says where a folder is.", "is_folder", func(m metric.Metric) bool { return m.Folder })
	f.some(all, "What its numbers are measured in.", "unit", "Unit", func(m metric.Metric) string {
		if m.Unit == (metric.Unit{}) {
			return ""
		}
		return "Unit::" + camel(m.Unit.String())
	})
	f.some(all, "How often atmosd reads it while a window watches, unless something else says when.", "every", "Duration", func(m metric.Metric) string {
		if m.Clock() == 0 {
			return ""
		}
		return fmt.Sprintf("Duration::from_millis(%d)", m.Clock().Milliseconds())
	})
	f.some(all, "The lowest and highest value of a level, and how finely it is set.", "range", "(f64, f64, f64)", func(m metric.Metric) string {
		if m.Kind != metric.KindLevel {
			return ""
		}
		return fmt.Sprintf("(%s, %s, %s)", float(m.Min), float(m.Max), float(m.Step))
	})
	f.some(all, "What a level is unless somebody changes it, where that is the same on every machine.", "usual", "f64", func(m metric.Metric) string {
		if m.Usual == nil {
			return ""
		}
		return float(*m.Usual)
	})
	f.some(all, "What a choice offers when that is always the same. Others come with the reading.", "options", "&'static [&'static str]", func(m metric.Metric) string {
		if m.Options == nil {
			return ""
		}
		return fmt.Sprintf("&[%s]", quoted(m.Options))
	})
	f.some(all, "What a text says where there is none of it, or where it is off.", "without", "&'static str", func(m metric.Metric) string {
		if m.Without == "" {
			return ""
		}
		return strconv.Quote(m.Without)
	})
	f.some(all, "How far back its history goes.", "recorded", "Duration", func(m metric.Metric) string {
		if m.Kind != metric.KindTimeseries || m.Keep.Span() == 0 {
			return ""
		}
		return fmt.Sprintf("Duration::from_secs(%.0f)", m.Keep.Span().Seconds())
	})
	f.put("}")
}

// each writes a function that every metric has an answer to.
func (f *file) each(all []metric.Metric, name, result string, answer func(metric.Metric) string) {
	f.put("")
	f.put("    pub fn %s(self) -> %s {", name, result)
	f.put("        match self {")
	for _, m := range all {
		f.put("            Metric::%s => %s,", camel(m.Name), answer(m))
	}
	f.put("        }")
	f.put("    }")
}

// some writes a function that only some metrics have an answer to.
func (f *file) some(all []metric.Metric, comment, name, result string, answer func(metric.Metric) string) {
	f.put("")
	f.put("    /// %s", comment)
	f.put("    pub fn %s(self) -> Option<%s> {", name, result)
	f.put("        match self {")
	none := false
	for _, m := range all {
		if a := answer(m); a != "" {
			f.put("            Metric::%s => Some(%s),", camel(m.Name), a)
		} else {
			none = true
		}
	}
	if none {
		f.put("            _ => None,")
	}
	f.put("        }")
	f.put("    }")
}

// which writes a function that says which metrics are of a sort.
func (f *file) which(all []metric.Metric, comment, name string, is func(metric.Metric) bool) {
	f.put("")
	f.put("    /// %s", comment)
	f.put("    pub fn %s(self) -> bool {", name)
	f.put("        matches!(")
	f.put("            self,")
	or := "Metric::"
	for _, m := range all {
		if is(m) {
			f.put("            %s%s", or, camel(m.Name))
			or = "    | Metric::"
		}
	}
	f.put("        )")
	f.put("    }")
}

func (f *file) actions(actions []metric.Action) {
	f.put("")
	f.put("/// Something to do that has no value of its own.")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]")
	f.put("pub enum Action {")
	for _, a := range actions {
		f.put("    %s,", camel(a.Name))
	}
	f.put("}")
}

func (f *file) aboutActions(actions []metric.Action) {
	f.put("")
	f.put("impl Action {")
	f.put("    pub const ALL: &'static [Action] = &[")
	for _, a := range actions {
		f.put("        Action::%s,", camel(a.Name))
	}
	f.put("    ];")
	f.put("")
	f.put("    pub fn name(self) -> &'static str {")
	f.put("        match self {")
	for _, a := range actions {
		f.put("            Action::%s => %q,", camel(a.Name), a.Name)
	}
	f.put("        }")
	f.put("    }")
	f.put("")
	f.put("    /// What it needs to know: each name, whether it is a \"number\", a \"flag\" or \"text\", and")
	f.put("    /// whether it must be given.")
	f.put("    pub fn takes(self) -> &'static [(&'static str, &'static str, bool)] {")
	f.put("        match self {")
	for _, a := range actions {
		if len(a.Takes) == 0 {
			continue
		}
		var takes []string
		for _, c := range a.Takes {
			takes = append(takes, fmt.Sprintf("(%q, %q, %t)", c.Name, c.Holds(), !c.MayBeMissing))
		}
		f.put("            Action::%s => &[%s],", camel(a.Name), strings.Join(takes, ", "))
	}
	f.put("            _ => &[],")
	f.put("        }")
	f.put("    }")
	f.put("}")
}

// row writes what a table has in each row.
func (f *file) row(m metric.Metric) {
	f.put("")
	f.put("/// A row of `%s`.", m.Name)
	f.put("#[derive(Clone, PartialEq, Debug, Deserialize)]")
	f.put("pub struct %sRow {", camel(m.Name))
	for _, c := range m.Columns {
		kind := map[string]string{
			"number": "f64", "flag": "bool", "text": "String", "list": "Vec<String>", "options": "Vec<Offered>",
		}[c.Holds()]
		if c.MayBeMissing {
			kind = "Option<" + kind + ">"
		}
		f.put("    pub %s: %s,", c.Name, kind)
	}
	f.put("}")
	f.put("")
	f.put("impl Row for %sRow {", camel(m.Name))
	f.put("    const METRIC: Metric = Metric::%s;", camel(m.Name))
	f.put("}")
}

// camel turns cpu.thread.usage into CpuThreadUsage.
func camel(name string) string {
	var b strings.Builder
	for _, word := range strings.FieldsFunc(name, func(r rune) bool { return r == '.' || r == '_' }) {
		b.WriteString(strings.ToUpper(word[:1]) + word[1:])
	}
	return b.String()
}

func quoted(all []string) string {
	out := make([]string, len(all))
	for i, s := range all {
		out[i] = fmt.Sprintf("%q", s)
	}
	return strings.Join(out, ", ")
}

// float writes a number so that Rust reads a float.
func float(v float64) string {
	s := strconv.FormatFloat(v, 'f', -1, 64)
	if !strings.Contains(s, ".") {
		s += ".0"
	}
	return s
}
