package rows

import (
	"strings"
	"unicode"
	"unicode/utf8"
)

// tail is a version without its epoch: "7.3.10-4" for "1:7.3.10-4".
func tail(v string) string {
	_, after, found := strings.Cut(v, ":")
	if !found {
		return v
	}
	return after
}

// version is the version that a program's makers gave it: "7.3.10" for "1:7.3.10-4". The rest is Arch's count of how
// often it was packaged.
func version(v string) string {
	all := tail(v)
	if i := strings.LastIndex(all, "-"); i >= 0 {
		return all[:i]
	}
	return all
}

// newer is what is new about a version that goes from was to now: "11" of "7.3.10 → 7.3.11". It is empty if nothing is.
func newer(was, now string) string {
	same := 0
	for same < min(len(was), len(now)) {
		a, size := utf8.DecodeRuneInString(was[same:])
		if b, _ := utf8.DecodeRuneInString(now[same:]); a != b {
			break
		}
		same += size
	}
	if endsPart(was[same:]) && endsPart(now[same:]) {
		at := strings.IndexFunc(now[same:], isWord)
		if at < 0 {
			return ""
		}
		return now[same+at:]
	}
	same -= len(now[:same]) - len(strings.TrimRightFunc(now[:same], isWord))
	return now[same:]
}

// endsPart is whether a rest of a version does not go on with a letter or a number.
func endsPart(rest string) bool {
	r, _ := utf8.DecodeRuneInString(rest)
	return !isWord(r)
}

func isWord(r rune) bool { return unicode.IsLetter(r) || unicode.IsNumber(r) }
