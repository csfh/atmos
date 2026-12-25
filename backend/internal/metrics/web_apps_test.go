package metrics

import (
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestWebAddress(t *testing.T) {
	for typed, want := range map[string]string{
		"example.com":                     "https://example.com",
		" example.com/a?b=c#d ":           "https://example.com/a?b=c#d",
		"http://example.com":              "http://example.com",
		"HTTPS://Example.com":             "HTTPS://Example.com",
		"localhost:3000":                  "http://localhost:3000",
		"127.0.0.1:8080/x":                "http://127.0.0.1:8080/x",
		"intranet":                        "https://intranet",
		"münchen.de":                      "https://münchen.de",
		"":                                "",
		"two words":                       "",
		"javascript:alert(1)":             "",
		"file:///etc/passwd":              "",
		"mailto:somebody@example.com":     "",
		"https://user:secret@example.com": "",
		"https://":                        "",
		"--help":                          "",
	} {
		if got, err := webAddress(typed); got != want || (err == nil) != (want != "") {
			t.Errorf("%q: %q, %v", typed, got, err)
		}
	}
}

func TestWebAppName(t *testing.T) {
	for name, want := range map[string]string{
		"Mail": "", "Café": "", "音楽": "", "Levi's": "", "Q&A (work)": "", "2048": "", "हिन्दी": "",
		"a/b": "the name can't contain /", "a, b": "the name can't contain ,", `a"b`: `the name can't contain "`,
		"../x": "the name has to start with a letter or digit", "-x": "the name has to start with a letter or digit", " x": "the name has to start with a letter or digit",
		"a\nb": "this can't be the name of an app", "": "this can't be the name of an app",
	} {
		said := ""
		if err := webAppName(name); err != nil {
			said = err.Error()
		}
		if said != want {
			t.Errorf("%q: %q, not %q", name, said, want)
		}
	}
}

// Omarchy's command writes over an app of the same name, whatever it is.
func TestAWebAppNeverReplacesAnApp(t *testing.T) {
	h := metric.NewHost(machine(t, "before"), time.Now())
	before := h.Did()
	// Firefox is a package's and called by its name, "removed" is hidden.
	for _, name := range []string{"Mail", "mail", "Firefox", "firefox", "removed"} {
		if _, err := addWebApp(h, metric.Args{"name": name, "address": "example.com"}); err == nil {
			t.Errorf("%s is replaced", name)
		}
	}
	if did := h.Did(); !slices.Equal(did, before) {
		t.Errorf("it ran %q", did)
	}
}
