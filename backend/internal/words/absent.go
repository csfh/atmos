package words

import "strings"

// looked is what a reason has in it that names a program or a file. It is about how something was looked for, and
// doesn't say by itself that it isn't there.
var looked = []string{"Atmos service", "no such file", "doesn't exist", "is not installed", "is not running"}

// Absent is why something isn't there. Most reasons say it all: "No battery", "Night light is off".
func Absent(reason string) string {
	for _, part := range looked {
		if strings.Contains(reason, part) {
			return "Not available: " + reason
		}
	}
	return Raised(reason)
}
