package metrics

import (
	"errors"
	"fmt"
	"strings"
	"time"
	"unicode/utf8"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// gitFiles are where Git keeps what holds for all repositories of a user.
var gitFiles = []string{".gitconfig", ".config/git/config"}

func init() {
	identity := func(name, key, option string, check func(string) error) {
		Register(Text{
			Name: name, On: Files(5*time.Second, gitFiles...), Keep: NoHistory,
			Read: func(h *Host) (string, error) { return gitSetting(h, key) },
			// Empty only when it is taken back to what it was, as nobody can save an empty dialog.
			Check: func(text string) error {
				if text == "" {
					return nil
				}
				return check(text)
			},
			Write: func(h *Host, text string) error {
				if text == "" {
					return h.Run("git", "config", "--global", "--unset-all", key)
				}
				// Omarchy's own command also adds a sequence of the Compose key that types it.
				return h.Run("omarchy-setup-git", option, text)
			},
		})
	}
	identity("accounts.git_name", "user.name", "--name", func(name string) error {
		if err := oneLine(name); err != nil {
			return err
		}
		// Git leaves them out, as they stand around the address.
		if strings.ContainsAny(name, "<>") || utf8.RuneCountInString(name) > nameLimit {
			return fmt.Errorf("a name can have up to %d characters, without angle brackets", nameLimit)
		}
		return nil
	})
	identity("accounts.git_email", "user.email", "--email", func(email string) error {
		who, where, _ := strings.Cut(email, "@")
		if who == "" || where == "" || strings.ContainsAny(email, " \t\n\r\x00<>") || strings.Contains(where, "@") || len(email) > 254 {
			return errors.New("this isn't an email address")
		}
		return nil
	})
}

// gitSetting is what Git is told for all repositories, or "" when it isn't.
func gitSetting(h *Host, key string) (string, error) {
	if !h.Has("git") {
		return "", Absent("Git isn't installed")
	}
	// It fails without any of them.
	if !h.Exists(h.Home(gitFiles[0])) && !h.Exists(h.Home(gitFiles[1])) {
		return "", nil
	}
	all, err := h.Command("git", "config", "--global", "--includes", "--list")
	var set string
	for line := range strings.Lines(all) {
		// The last one holds.
		if text, ok := strings.CutPrefix(strings.TrimRight(line, "\n"), key+"="); ok {
			set = text
		}
	}
	return set, err
}
