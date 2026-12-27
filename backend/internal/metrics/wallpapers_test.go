package metrics

import "testing"

func TestAPictureIsKnownByItsStart(t *testing.T) {
	for start, want := range map[string]bool{
		"\x89PNG\r\n\x1a\n": true, "\xff\xd8\xff\xe0": true, "GIF89a": true, "RIFF\x24\x00\x00\x00WEBPVP8 ": true,
		"RIFF\x24\x00\x00\x00WAVEfmt ": false, "RIFF": false, "": false, "<svg>": false,
	} {
		if isPicture([]byte(start)) != want {
			t.Errorf("%q is one: %v", start, !want)
		}
	}
}
