package rows

import (
	"os"
	"strings"
	"testing"
)

// Every symbol that Omarchy types has a name, where Omarchy is installed.
func TestSymbolsHaveNames(t *testing.T) {
	file, err := os.ReadFile("/usr/share/omarchy/default/xcompose")
	if err != nil {
		t.Skip("Omarchy is not installed here")
	}
	var texts []string
	for line := range strings.SplitSeq(string(file), "\n") {
		if _, rest, ok := strings.Cut(line, `: "`); ok {
			text, _, _ := strings.Cut(rest, `"`)
			texts = append(texts, text)
		}
	}
	if len(texts) <= 10 {
		t.Fatalf("only %d symbols in the file", len(texts))
	}
	for _, text := range texts {
		if symbolName(text) == "" {
			t.Errorf("%s has no name", text)
		}
	}
	if symbolName("ann@example.org") != "" {
		t.Error("a text has a name")
	}
}
