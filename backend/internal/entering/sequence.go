package entering

import (
	"slices"
	"strings"
)

// Sequence is the keys of a Compose sequence typed as "space n" or "omw", as the list has them: "Space", "n".
func Sequence(typed string) []string {
	var keys []string
	for part := range strings.FieldsSeq(typed) {
		if i := slices.IndexFunc(namedKeys, func(key string) bool { return strings.EqualFold(key, part) }); i >= 0 {
			keys = append(keys, namedKeys[i])
			continue
		}
		for _, r := range part {
			keys = append(keys, string(r))
		}
	}
	return keys
}

// namedKeys are those of a Compose sequence that are written as words.
var namedKeys = []string{"Space", "Up", "Down", "Left", "Right", "Tab"}
