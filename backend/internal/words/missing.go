package words

import "strings"

// Missing is what to ask for in a field that is left empty: "Enter a name", but "Enter the keys".
func Missing(label string) string {
	article := "a"
	if strings.HasSuffix(label, "s") && !strings.HasSuffix(label, "ss") || label == "Text" {
		article = "the"
	}
	return "Enter " + article + " " + Within(label)
}
