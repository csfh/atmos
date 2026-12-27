package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "input.compose", On: Files(5*time.Second, composeFile), Key: "keys",
		Columns: []Column{TextColumn("keys"), TextColumn("text"), FlagColumn("own")},
		Read:    composed,
	})
	keys, text := TextColumn("keys"), TextColumn("text")
	Offer(Action{Name: "input.add_compose", Queue: "compose", Takes: []Column{keys, text},
		Changes: func(_ *Host, a Args) (Effect, error) {
			now, err := ComposeKeys(a.Text("keys"))
			return Effect{Of: now, Undo: Back("input.remove_compose", Args{"keys": now})}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", compose(h, "", a.Text("keys"), a.Text("text")) }})
	Offer(Action{Name: "input.change_compose", Queue: "compose", Takes: []Column{TextColumn("was"), keys, text},
		Changes: func(h *Host, a Args) (Effect, error) {
			was, had, err := ownSequence(h, a.Text("was"))
			if err != nil {
				return Effect{}, err
			}
			now, err := ComposeKeys(a.Text("keys"))
			return Effect{Of: now, Undo: Back("input.change_compose", Args{"was": now, "keys": was, "text": had})}, err
		},
		Run: func(h *Host, a Args) (string, error) {
			return "", compose(h, a.Text("was"), a.Text("keys"), a.Text("text"))
		}})
	Offer(Action{Name: "input.remove_compose", Queue: "compose", Takes: []Column{keys},
		Changes: func(h *Host, a Args) (Effect, error) {
			was, had, err := ownSequence(h, a.Text("keys"))
			return Effect{Of: was, Undo: Back("input.add_compose", Args{"keys": was, "text": had})}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", compose(h, a.Text("keys"), "", "") }})
}

// ComposeKeys are the keys of a sequence that somebody typed, as they are in the list.
func ComposeKeys(typed string) (string, error) {
	syms, err := composeSyms(typed)
	return composeShown(syms), About("keys", err)
}

// ownSequence has the keys of one that the user added, as they are in the list, and what they type.
func ownSequence(h *Host, typed string) (keys, text string, err error) {
	syms, err := composeSyms(typed)
	if err != nil {
		return "", "", err
	}
	all, err := compositions(h, h.Home(composeFile), "", true, 0)
	if err != nil {
		return "", "", err
	}
	i := slices.IndexFunc(all, func(c composition) bool { return c.own && slices.Equal(c.syms, syms) })
	if i < 0 {
		return "", "", notOwnSequence(syms)
	}
	return composeShown(syms), all[i].text, nil
}

func notOwnSequence(syms []string) error {
	return fmt.Errorf("there is no sequence of yours with the keys %s", composeShown(syms))
}

var (
	// A sequence, up to and with its text. What follows is a name for it, or a comment.
	composeLine = regexp.MustCompile(`^\s*<Multi_key>((?:\s*<\w+>)+)\s*:\s*"((?:[^"\\]|\\.)*)"`)
	composeKey  = regexp.MustCompile(`<(\w+)>`)
	composeAlso = regexp.MustCompile(`^\s*include\s+"([^"]+)"`)

	composeText   = strings.NewReplacer(`\\`, `\`, `\"`, `"`)
	composeQuoted = strings.NewReplacer(`\`, `\\`, `"`, `\"`)
)

// composed lists them with the own ones first.
func composed(h *Host) ([]Row, error) {
	all, err := compositions(h, h.Home(composeFile), "", true, 0)
	var own, others []Row
	for _, c := range all {
		if c.own {
			own = append(own, c.row())
		} else {
			others = append(others, c.row())
		}
	}
	return append(own, others...), err
}

// compose has keys type a text, in place of what was. Without keys, what was only goes. One of X's only gives way to
// what was there before.
func compose(h *Host, was, keys, text string) error {
	file := h.Home(composeFile)
	x := xCompose(h)
	if h.Restoring() {
		x = ""
	}
	all, err := compositions(h, file, x, true, 0)
	if err != nil {
		return err
	}
	var old []string
	if was != "" {
		if old, err = composeSyms(was); err != nil {
			return err
		}
		if !slices.ContainsFunc(all, func(c composition) bool { return c.own && slices.Equal(c.syms, old) }) {
			return notOwnSequence(old)
		}
	}
	line := ""
	if keys != "" || was == "" {
		syms, err := composeSyms(keys)
		if err != nil {
			return About("keys", err)
		}
		text = strings.TrimSpace(text)
		if err := cmp.Or(About("text", checkComposed(text)), About("keys", composeFree(all, syms, old))); err != nil {
			return err
		}
		line = "<Multi_key> <" + strings.Join(syms, "> <") + `> : "` + composeQuoted.Replace(text) + `"`
	}
	err = h.Edit(file, func(had string) (string, error) { return withCompose(had, old, line), nil })
	if err != nil {
		return err
	}
	if err := h.Run("omarchy-restart-xcompose"); err != nil {
		return fmt.Errorf("saved, but it works only after you sign in again: %w", err)
	}
	return nil
}

// checkComposed is what is wrong with a text to type.
func checkComposed(text string) error {
	switch {
	case text == "":
		return errors.New("the text can't be empty")
	case strings.ContainsAny(text, "\n\r\x00"):
		return errors.New("the text can only be one line")
	case len(text) > 255:
		return errors.New("the text is too long")
	}
	return nil
}

// composeFree is what else these keys, or the first of them, already type, but for the old ones.
func composeFree(all []composition, syms, old []string) error {
	for _, c := range all {
		switch {
		case slices.Equal(c.syms, old) || !c.overlaps(syms):
		case len(c.syms) == len(syms):
			return fmt.Errorf("the keys %s already type %s", composeShown(syms), c.text)
		default:
			return fmt.Errorf("the keys overlap with %s, which type %s", composeShown(c.syms), c.text)
		}
	}
	return nil
}
