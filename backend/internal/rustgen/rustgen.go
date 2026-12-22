// Package rustgen writes the window's side of the metric definitions, so a name or unit can't
// differ between the two.
package rustgen

import (
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Path is where the file goes, from the backend directory.
const Path = "../src/metrics/generated.rs"

func Source(all []metric.Metric) string {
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
		if m.Beat() == 0 {
			return ""
		}
		return fmt.Sprintf("Duration::from_millis(%d)", m.Beat().Milliseconds())
	})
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
