package words

import (
	"fmt"
	"strings"
)

// Few are names in one line: all of three, or else the first two and how many there are besides.
func Few(names []string) string {
	if len(names) <= 3 {
		return strings.Join(names, ", ")
	}
	return fmt.Sprintf("%s, and %d more", strings.Join(names[:2], ", "), len(names)-2)
}
