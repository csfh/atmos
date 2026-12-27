package metrics

import (
	"errors"
	"fmt"
	"path"
	"strings"
	"unicode"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "apps.add_terminal", Queue: "apps", Takes: []Column{TextColumn("name"), TextColumn("command")}, Changes: addsApp, Run: addTerminalApp})
}

// addTerminalApp has Omarchy make a launcher that runs a command in a terminal window.
func addTerminalApp(h *Host, a Args) (string, error) {
	name := a.Text("name")
	if err := unusedAppName(h, name); err != nil {
		return "", About("name", err)
	}
	command, program, err := terminalCommand(h, a.Text("command"))
	if err != nil {
		return "", About("command", err)
	}
	// Omarchy takes any name for an icon. One that nothing has would leave the launcher without a picture.
	icon := path.Base(program)
	if path.Ext(icon) != "" || newIcons(h).of(icon) == "" {
		icon = "omarchy-terminal"
	}
	return "", h.Run("omarchy-tui-install", name, command, "tile", icon)
}

// withoutShell says what a command has in it that takes a shell. A launcher has none to give this a meaning: all of it
// would go to the program as it stands.
func withoutShell(command string) error {
	var quote rune
	for _, r := range command {
		switch {
		case quote != 0:
			if r == quote {
				quote = 0
			}
		case r == '\'' || r == '"':
			quote = r
		case strings.ContainsRune("|&;<>`$", r):
			return fmt.Errorf("the command can't use %c outside of quotes, as in sh -c '…'", r)
		}
	}
	if quote != 0 {
		return fmt.Errorf("the command has a %c without another to close it", quote)
	}
	return nil
}

// terminalCommand is a command as a launcher holds it, and the program that it starts.
func terminalCommand(h *Host, typed string) (command, program string, err error) {
	command = strings.TrimSpace(typed)
	if command == "" || strings.ContainsFunc(command, unicode.IsControl) {
		return "", "", errors.New("the command has to be a single line")
	}
	if err := withoutShell(command); err != nil {
		return "", "", err
	}
	program, rest, _ := strings.Cut(command, " ")
	// Nor does it know whose home that is.
	if under, ok := strings.CutPrefix(program, "~/"); ok {
		program = h.Home(under)
	}
	switch {
	case strings.ContainsAny(program, `'"\`) || strings.HasPrefix(program, "-"):
		return "", "", errors.New("the command has to start with the name of a program")
	case path.IsAbs(program) && h.Exists(program), !strings.Contains(program, "/") && h.Has(program):
	default:
		return "", "", fmt.Errorf("the command starts with %s, which isn't an installed program", program)
	}
	// In a launcher a % stands for a file to open, and two for the sign itself.
	return strings.ReplaceAll(strings.TrimSpace(program+" "+rest), "%", "%%"), program, nil
}
