package words

import (
	"fmt"
	"strings"
)

// Storage is how much a drive or a file holds. As on the label of a drive, a kilobyte is 1000 bytes, and so it is for
// speeds.
func Storage(bytes float64) string { return size(bytes, 1000) }

// InMemory is a size in memory, where a kilobyte is 1024 bytes: a module of 16 GB says so too.
func InMemory(bytes float64) string { return size(bytes, 1024) }

// Whole is the size of something that keeps it, such as a drive: "4 TB", as on its label, and not "4.0 TB". A decimal
// that says nothing is only there to keep the width of a reading.
func Whole(size string) string { return strings.Replace(size, ".0 ", " ", 1) }

// size has a decimal up to 100, where it still tells something: "1.5 KB", "250 MB". It never has more than three
// digits, so that a reading keeps its width and the larger of two looks larger.
func size(v, thousand float64) string {
	unit := "B"
	for _, larger := range []string{"KB", "MB", "GB", "TB"} {
		// What rounds to 1000 is about one of the next.
		if v < 999.5 {
			break
		}
		v, unit = v/thousand, larger
	}
	if unit != "B" && v < 99.95 {
		return fmt.Sprintf("%.1f %s", v, unit)
	}
	return whole(v) + " " + unit
}
