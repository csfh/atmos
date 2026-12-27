package metrics

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"os"
	"path"
	"strings"
	"time"
	"unicode/utf8"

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
			if strings.ContainsAny(name, ":,=") || utf8.RuneCountInString(name) > nameLimit {
				return fmt.Errorf("a name can have up to %d characters, without colons, commas, or equals signs", nameLimit)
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
	Register(Table{
		Name: "accounts.groups", On: Every(time.Minute), Key: "name", Columns: []Column{TextColumn("name")},
		Read: func(h *Host) ([]Row, error) {
			all, err := groups(h)
			rows := make([]Row, len(all))
			for i, name := range all {
				rows[i] = Row{"name": name}
			}
			return rows, err
		},
	})
	Register(Text{
		Name: "accounts.picture", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if file := h.Home(accountPicture); h.Exists(file) {
				return file, nil
			}
			return "", Lacks("picture")
		},
	})
	// Without a file there is no picture any more.
	Offer(Action{Name: "accounts.set_picture", Takes: []Column{TextColumn("file")},
		Changes: func(h *Host, a Args) (Effect, error) {
			does := Effect{Of: "no picture"}
			if a.Text("file") != "" {
				does.Of = pictureName(a.Text("file"))
			}
			file, _, err := formerPicture(h)
			does.Undo = Back("accounts.set_picture", Args{"file": file})
			return does, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", setPicture(h, a.Text("file")) },
	})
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
	return accountOf(h, h.User().Uid)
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
	if u := h.User(); u.Uid == id && u.Username != "" { // kept elsewhere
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
		return nil, fmt.Errorf("choose a picture of up to %d MB", protocol.PictureLimit>>20)
	}
	data, err := os.ReadFile(h.Path(file))
	if err == nil && !isPicture(data) {
		err = errNoPicture
	}
	return data, err
}

const (
	accountPicture = ".face"
	// formerPictures has those that the account had before, by what is in them.
	formerPictures = ".local/state/atmos/pictures"
)

// formerPicture is the one that the account has now, whatever that is, and where it is kept once there is another.
// Without one that is "".
func formerPicture(h *Host) (file string, data []byte, err error) {
	now := h.Home(accountPicture)
	if !h.Exists(now) {
		return "", nil, nil
	}
	if data, err = h.File(now); err != nil {
		return "", nil, err
	}
	return h.Home(fmt.Sprintf("%s/%x", formerPictures, sha256.Sum256(data))), data, nil
}

func setPicture(h *Host, file string) error {
	var data []byte
	var err error
	switch {
	case file == "":
	case path.Dir(file) == h.Home(formerPictures): // it was good enough before
		data, err = h.File(file)
	default:
		data, err = chosenPicture(h, file)
	}
	if err != nil {
		return About("file", err)
	}
	kept, former, err := formerPicture(h)
	if err != nil {
		return err
	}
	if kept != "" {
		if err := h.Edit(kept, func(string) (string, error) { return string(former), nil }); err != nil {
			return err
		}
	}
	for _, name := range []string{accountPicture, ".face.icon"} {
		if err := h.Edit(h.Home(name), func(string) (string, error) { return string(data), nil }); err != nil {
			return err
		}
	}
	return nil
}
