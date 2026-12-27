package words

import "strings"

// Path is written with a tilde for the home folder.
func Path(path, home string) string {
	home = strings.TrimRight(home, "/")
	rest, within := strings.CutPrefix(path, home)
	if home == "" || !within || rest != "" && rest[0] != '/' {
		return path
	}
	return "~" + rest
}
