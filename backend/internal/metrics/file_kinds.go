package metrics

import (
	"bytes"
	"slices"
)

// isPicture is whether a file that begins like this is a PNG, JPEG, WebP or GIF.
func isPicture(start []byte) bool {
	// Sound can be in the same container.
	webp := len(start) >= 12 && string(start[:4]) == "RIFF" && string(start[8:12]) == "WEBP"
	kinds := []string{"\x89PNG", "\xff\xd8\xff", "GIF8"}
	return webp || slices.ContainsFunc(kinds, func(k string) bool { return bytes.HasPrefix(start, []byte(k)) })
}

// isVideo is whether it is a WebM, or an MP4, which names its kind after four bytes.
func isVideo(start []byte) bool {
	return bytes.HasPrefix(start, []byte("\x1a\x45\xdf\xa3")) || len(start) >= 8 && string(start[4:8]) == "ftyp"
}
