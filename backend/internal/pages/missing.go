package pages

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// lack is why a machine doesn't have some settings of a section.
type lack struct {
	reason string
	mend   *metric.Step
	labels []string
	keys   []string
}

// missing are the lines for settings that this machine doesn't have for one and the same reason, by each of them.
func (s Section) missing(m machine.Machine) map[string]*view.Item {
	var all []*lack
	others := 0
	for _, item := range s.Items {
		if item.kind != view.Setting {
			// Such as a button that tests what isn't there, which says itself what it needs.
			if item.kind != view.Note && (item.run == nil || actionWaits(m, item.run.action) == "") {
				others++
			}
			continue
		}
		why := item.lacks(m)
		if why == nil {
			others++
			continue
		}
		all = append(all, why)
	}
	lines := map[string]*view.Item{}
	for _, why := range together(all) {
		if len(why.keys) < 2 {
			others++
			continue
		}
		others += len(why.keys)
		for _, key := range why.keys {
			lines[key] = nil
		}
	}
	for _, why := range together(all) {
		if len(why.keys) > 1 {
			line := why.line(len(why.keys) == others)
			for _, key := range why.keys {
				lines[key] = line
			}
		}
	}
	return lines
}

// lacks is why this machine doesn't have a setting, or nil if it does or nobody knows.
func (i Item) lacks(m machine.Machine) *lack {
	name, now := i.metric(), m.Reading(i.metric())
	switch {
	case lacksTouchpad(m, name):
		return &lack{reason: "no " + touchpad, labels: []string{i.label}, keys: []string{name}}
	case now.State == metric.Unavailable && now.Reason != "":
		return &lack{reason: now.Reason, mend: now.Mend, labels: []string{i.label}, keys: []string{name}}
	}
	return nil
}

// together has one for each reason.
func together(all []*lack) []*lack {
	var out []*lack
	by := map[string]*lack{}
	for _, why := range all {
		had, ok := by[why.reason]
		if !ok {
			copied := *why
			by[why.reason], out = &copied, append(out, &copied)
			continue
		}
		had.labels = append(had.labels, words.Within(why.labels[0]))
		had.keys = append(had.keys, why.keys...)
	}
	return out
}

// line says that a machine doesn't have several settings, which may be all of their section: then its title says what
// they would have been about.
func (l *lack) line(all bool) *view.Item {
	labels := strings.Join(l.labels, ", ")
	out := &view.Item{Kind: view.Note, Key: "missing " + l.keys[0], For: l.keys}
	if button := starts(l.mend); button != nil {
		out.Kind, out.Label, out.Absent = view.Setting, labels, true
		out.Hint = words.Sentence(words.Raised(l.reason)) + " Asks for your password."
		out.Buttons = []view.Button{*button}
		return out
	}
	switch says := words.Absent(l.reason); {
	case !all:
		out.Label = labels + ": " + l.reason + "."
	case strings.Contains(says, ": "):
		out.Label = words.Sentence(says)
	default: // as lists say that they are empty
		out.Label = says
	}
	return out
}

// Why is why this machine doesn't have the setting, or the reading, or the chart, as the words of the pages say it. It
// is empty when it has it, or nobody knows yet.
func (i Item) Why(m machine.Machine) string {
	if why := i.lacks(m); why != nil {
		return why.reason
	}
	return ""
}
