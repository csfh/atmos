package metric

import (
	"cmp"
	"errors"
	"fmt"
	"io/fs"
	"os/exec"
	"regexp"
	"strings"
	"unicode"
	"unicode/utf8"
)

// ErrDismissed is that somebody closed what asked them for something, such as their password or a file. They know, so
// it is no failure to tell them of.
var ErrDismissed = errors.New("it was called off")

// ErrNotAllowed is that the password was wrong, or that there is no way to ask for it.
var ErrNotAllowed error = notAllowed{}

type notAllowed struct{}

func (notAllowed) Error() string { return "permission was not given" }

func (notAllowed) Is(target error) bool { return target == fs.ErrPermission }

// refusal is the error of a program that ran to its end, which for some is how they say no.
type refusal struct{ error }

// Refused is whether an error is such a no, and not that the program couldn't be asked.
func Refused(err error) bool {
	var no refusal
	return errors.As(err, &no)
}

// refused is why a program failed: the last of what it printed, where problems belong or else anywhere.
func refused(exit *exec.ExitError, name, problem, out string) error {
	reason := cmp.Or(complaint(name, problem), complaint(name, out), fmt.Sprintf("%s failed without giving a reason (%s)", name, exit))
	// One that was stopped from outside has no exit code.
	if exit.ExitCode() > 0 {
		return refusal{errors.New(reason)}
	}
	return errors.New(reason)
}

var (
	// terminal matches what colors text in a terminal, or moves in it.
	terminal = regexp.MustCompile(`\x1b(\[[0-9;?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\)|[@-Z\\-_])`)
	// loud begins what programs say when they fail.
	loud = regexp.MustCompile(`^(?i:(fatal )?error|failed|fatal):\s+`)
	// aside says where to read more, or what else to try, after the reason.
	aside   = regexp.MustCompile(`^(Hint: |See .* for details\.?$|To force a start use )`)
	seeAlso = regexp.MustCompile(`(\.) See .* for details\.?$`)
)

// complaint is the last line that a program printed, for people to read. A sentence stands for
// itself; anything else follows the name of the program. nmcli and systemctl end with where to read
// more, which is not the reason.
func complaint(name, printed string) string {
	text := ""
	for l := range strings.Lines(terminal.ReplaceAllString(printed, "")) {
		// What follows a lone \r was written over the line.
		l = strings.TrimSpace(l)
		l = l[strings.LastIndexByte(l, '\r')+1:]
		l = strings.TrimSpace(strings.Map(func(r rune) rune {
			if unicode.IsControl(r) {
				return ' '
			}
			return r
		}, l))
		if l != "" && (text == "" || !aside.MatchString(l)) {
			text = seeAlso.ReplaceAllString(l, "$1")
		}
	}
	text = strings.TrimSpace(strings.TrimPrefix(text, name+":"))
	if rest := loud.ReplaceAllString(text, ""); rest != "" {
		text = rest
	}
	if text == "" {
		return ""
	}
	if first, _ := utf8.DecodeRuneInString(text); unicode.IsUpper(first) && strings.Count(text, " ") >= 2 {
		return text
	}
	return name + ": " + text
}
