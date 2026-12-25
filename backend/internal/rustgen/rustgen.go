// Package rustgen writes the window's side of the metric definitions, so a name or unit can't
// differ between the two.
package rustgen

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Path is where the file goes, from the backend directory.
const Path = "../crates/metrics/src/generated.rs"

func Source(all []metric.Metric, actions []metric.Action) string {
	var b strings.Builder
	p := func(format string, args ...any) { fmt.Fprintf(&b, format+"\n", args...) }
	p("// Generated from backend/internal/metrics by `just build`. Do not edit.")
	p("")
	p("use std::time::Duration;")
	p("")
	p("use serde::Deserialize;")
	p("")
	p("use super::Row;")
	p("")
	p("/// Which definitions this was generated from. atmosd says its own when a window connects.")
	p("pub const CATALOGUE: &str = %q;", metric.Fingerprint(all))
	p("")
	p("#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]")
	p("pub enum Metric {")
	for _, m := range all {
		p("    /// `%s`, a %s", m.Name, m.Kind)
		p("    %s,", camel(m.Name))
	}
	p("}")
	p("")
	p("#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]")
	p("pub enum Kind {")
	for _, k := range []metric.Kind{
		metric.KindTimeseries, metric.KindToggle, metric.KindChoice, metric.KindLevel, metric.KindText, metric.KindFact, metric.KindTable,
	} {
		p("    %s,", camel(string(k)))
	}
	p("}")
	p("")
	p("#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]")
	p("pub enum Unit {")
	for _, u := range metric.Units() {
		p("    %s,", camel(u.String()))
	}
	p("}")
	p("")
	p("impl Metric {")
	p("    pub const ALL: &'static [Metric] = &[")
	for _, m := range all {
		p("        Metric::%s,", camel(m.Name))
	}
	p("    ];")
	p("")
	p("    pub fn name(self) -> &'static str {")
	p("        match self {")
	for _, m := range all {
		p("            Metric::%s => %q,", camel(m.Name), m.Name)
	}
	p("        }")
	p("    }")
	p("")
	p("    pub fn kind(self) -> Kind {")
	p("        match self {")
	for _, m := range all {
		p("            Metric::%s => Kind::%s,", camel(m.Name), camel(string(m.Kind)))
	}
	p("        }")
	p("    }")
	p("")
	// which writes a function that says which metrics are of a sort.
	which := func(comment, name string, is func(metric.Metric) bool) {
		p("    /// %s", comment)
		p("    pub fn %s(self) -> bool {", name)
		p("        matches!(")
		p("            self,")
		or := "Metric::"
		for _, m := range all {
			if is(m) {
				p("            %s%s", or, camel(m.Name))
				or = "    | Metric::"
			}
		}
		p("        )")
		p("    }")
	}
	which("Whether Atmos can change it.", "writable", func(m metric.Metric) bool { return m.Write != nil })
	p("")
	which("Whether a change to it is taken back unless somebody keeps it.", "on_trial", func(m metric.Metric) bool { return bool(m.Trial) })
	// some writes a function that only some metrics have an answer to.
	some := func(comment, name, result string, answer func(metric.Metric) string) {
		p("")
		p("    /// %s", comment)
		p("    pub fn %s(self) -> Option<%s> {", name, result)
		p("        match self {")
		none := false
		for _, m := range all {
			if a := answer(m); a != "" {
				p("            Metric::%s => Some(%s),", camel(m.Name), a)
			} else {
				none = true
			}
		}
		if none {
			p("            _ => None,")
		}
		p("        }")
		p("    }")
	}
	some("What its numbers are measured in.", "unit", "Unit", func(m metric.Metric) string {
		if m.Unit == (metric.Unit{}) {
			return ""
		}
		return "Unit::" + camel(m.Unit.String())
	})
	some("How often atmosd reads it while a window watches, unless something else says when.", "every", "Duration", func(m metric.Metric) string {
		if m.Clock() == 0 {
			return ""
		}
		return fmt.Sprintf("Duration::from_millis(%d)", m.Clock().Milliseconds())
	})
	some("The lowest and highest value of a level, and how finely it is set.", "range", "(f64, f64, f64)", func(m metric.Metric) string {
		if m.Kind != metric.KindLevel {
			return ""
		}
		return fmt.Sprintf("(%s, %s, %s)", float(m.Min), float(m.Max), float(m.Step))
	})
	some("What a choice offers when that is always the same. Others come with the reading.", "options", "&'static [&'static str]", func(m metric.Metric) string {
		if m.Options == nil {
			return ""
		}
		return fmt.Sprintf("&[%s]", quoted(m.Options))
	})
	some("How far back its history goes.", "recorded", "Duration", func(m metric.Metric) string {
		if m.Kind != metric.KindTimeseries || m.Keep.Span() == 0 {
			return ""
		}
		return fmt.Sprintf("Duration::from_secs(%.0f)", m.Keep.Span().Seconds())
	})
	p("}")
	p("")
	p("/// Something to do that has no value of its own.")
	p("#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]")
	p("pub enum Action {")
	for _, a := range actions {
		p("    %s,", camel(a.Name))
	}
	p("}")
	p("")
	p("impl Action {")
	p("    pub const ALL: &'static [Action] = &[")
	for _, a := range actions {
		p("        Action::%s,", camel(a.Name))
	}
	p("    ];")
	p("")
	p("    pub fn name(self) -> &'static str {")
	p("        match self {")
	for _, a := range actions {
		p("            Action::%s => %q,", camel(a.Name), a.Name)
	}
	p("        }")
	p("    }")
	p("")
	p("    /// What it needs to know: each name, whether it is a \"number\", a \"flag\" or \"text\", and")
	p("    /// whether it must be given.")
	p("    pub fn takes(self) -> &'static [(&'static str, &'static str, bool)] {")
	p("        match self {")
	for _, a := range actions {
		if len(a.Takes) == 0 {
			continue
		}
		var takes []string
		for _, c := range a.Takes {
			takes = append(takes, fmt.Sprintf("(%q, %q, %t)", c.Name, c.Holds(), !c.MayBeMissing))
		}
		p("            Action::%s => &[%s],", camel(a.Name), strings.Join(takes, ", "))
	}
	p("            _ => &[],")
	p("        }")
	p("    }")
	p("}")
	for _, m := range all {
		if m.Kind != metric.KindTable {
			continue
		}
		p("")
		p("/// A row of `%s`.", m.Name)
		p("#[derive(Clone, PartialEq, Debug, Deserialize)]")
		p("pub struct %sRow {", camel(m.Name))
		for _, c := range m.Columns {
			kind := map[string]string{"number": "f64", "flag": "bool", "text": "String"}[c.Holds()]
			if c.MayBeMissing {
				kind = "Option<" + kind + ">"
			}
			p("    pub %s: %s,", c.Name, kind)
		}
		p("}")
		p("")
		p("impl Row for %sRow {", camel(m.Name))
		p("    const METRIC: Metric = Metric::%s;", camel(m.Name))
		p("}")
	}
	return b.String()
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
