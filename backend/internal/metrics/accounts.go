package metrics

import (
	"errors"
	"os"
	"os/user"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

func init() {
	Register(Text{
		Name: "accounts.full_name", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			account, err := passwd(h)
			if err != nil {
				return "", err
			}
			name, _, _ := strings.Cut(account[4], ",")
			return name, nil
		},
		Check: func(name string) error {
			if err := oneLine(name); err != nil {
				return err
			}
			if strings.ContainsAny(name, ":,=") || len(name) > 100 {
				return errors.New("a name can have up to 100 characters, without colons, commas, or equals signs")
			}
			return nil
		},
		Write: func(h *Host, name string) error {
			account, err := passwd(h)
			if err != nil {
				return err
			}
			return h.Admin("usermod", "--comment", name, account[0])
		},
	})
	Register(Fact{Name: "accounts.user", Read: func(h *Host) (string, error) {
		account, err := passwd(h)
		if err != nil {
			return "", err
		}
		return account[0], nil
	}})
	Register(Text{
		Name: "accounts.groups", On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			groups, err := groups(h)
			return strings.Join(groups, ", "), err
		},
	})
	Register(Text{
		Name: "accounts.picture", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if file := h.Home(".face"); h.Exists(file) {
				return file, nil
			}
			return "", Absent("no picture")
		},
	})
	Offer(Action{Name: "accounts.set_picture", Takes: []Column{TextColumn("file")}, Changes: named(pictureGiven), Run: func(h *Host, a Args) (string, error) {
		return "", setPicture(h, a.Text("file"))
	}})
	Offer(Action{Name: "accounts.password", Run: func(h *Host, _ Args) (string, error) {
		// With an encrypted system drive this changes both, or the drive would keep the old one. Else it is passwd.
		return "Enter your new password in the terminal window that opens.", inTerminal(h, "omarchy-drive-password --login")
	}})
}

// groups are those that the account is a member of. One that was just joined counts after the next restart.
func groups(h *Host) ([]string, error) {
	account, err := passwd(h)
	if err != nil {
		return nil, err
	}
	out, err := h.CommandOf("/etc/group", "id", "-Gn", account[0])
	return strings.Fields(out), err
}

// passwd is the user's line in the account list.
func passwd(h *Host) ([]string, error) {
	id := strconv.Itoa(os.Getuid())
	if h.Pretending() {
		id = "1000"
	}
	return accountOf(h, id)
}

// accountOf returns the fields of an account in /etc/passwd.
func accountOf(h *Host, id string) ([]string, error) {
	text, err := h.File("/etc/passwd")
	if err != nil {
		return nil, err
	}
	for l := range strings.Lines(string(text)) {
		if f := strings.Split(strings.TrimSpace(l), ":"); len(f) == 7 && f[2] == id {
			return f, nil
		}
	}
	if u, err := user.Current(); err == nil && u.Uid == id && !h.Pretending() { // kept elsewhere
		return []string{u.Username, "", u.Uid, u.Gid, u.Name, u.HomeDir, ""}, nil
	}
	return nil, errors.New("/etc/passwd does not list this user")
}

var errNoPicture = errors.New("choose a PNG, JPEG, or WebP picture")

// chosenPicture is what is in a file, if that is a picture that every program can show.
func chosenPicture(h *Host, file string) ([]byte, error) {
	file, err := chosen(h, file)
	if err != nil {
		return nil, err
	}
	info, err := os.Stat(h.Path(file))
	if err != nil {
		return nil, err
	}
	if !info.Mode().IsRegular() {
		return nil, errNoPicture
	}
	if info.Size() > protocol.PictureLimit {
		return nil, errors.New("choose a picture of up to 5 MB")
	}
	data, err := os.ReadFile(h.Path(file))
	if err == nil && !isPicture(data) {
		err = errNoPicture
	}
	return data, err
}

func setPicture(h *Host, file string) error {
	data, err := chosenPicture(h, file)
	if err != nil {
		return About("file", err)
	}
	for _, name := range []string{".face", ".face.icon"} {
		if err := h.Edit(h.Home(name), func(string) (string, error) { return string(data), nil }); err != nil {
			return err
		}
	}
	return nil
}
