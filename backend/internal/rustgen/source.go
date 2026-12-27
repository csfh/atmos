package rustgen

import (
	"fmt"
	"strings"
)

// file is the source that is written so far.
type file struct{ strings.Builder }

func (f *file) put(format string, args ...any) { fmt.Fprintf(f, format+"\n", args...) }

// camel turns next_page into NextPage.
func camel(name string) string {
	var b strings.Builder
	for word := range strings.SplitSeq(name, "_") {
		b.WriteString(strings.ToUpper(word[:1]) + word[1:])
	}
	return b.String()
}
