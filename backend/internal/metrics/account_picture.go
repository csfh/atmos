package metrics

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"os"
	"path"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

func init() {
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
