package metrics

import (
	"errors"
	"fmt"
	"regexp"
	"strings"
	"unicode/utf8"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// wifiKey is what a password can be given as in its place.
var wifiKey = regexp.MustCompile(`^[0-9a-fA-F]{64}$`)

// wifiPassword says what is wrong with a password that no network can have.
func wifiPassword(password string) error {
	if n := utf8.RuneCountInString(password); n < 8 || n > 63 && !wifiKey.MatchString(password) {
		return errors.New("the password must be 8 to 63 characters long")
	}
	if strings.TrimSpace(password) != password {
		return errors.New("the password can't begin or end with a space")
	}
	return nil
}

// notJoined says plainly why a network was not joined, which NetworkManager tells in its own words.
func notJoined(err error, name string, typed bool) error {
	if err == nil {
		return nil
	}
	has := func(parts ...string) bool { return says(err, parts...) }
	switch {
	case has("secrets") && typed:
		return About("password", errors.New("the password is incorrect"))
	case has("secrets"):
		return errors.New("the saved password is incorrect. Forget this network, then connect to it again")
	case has("requires credentials"):
		return About("password", errors.New("a password is required for this network"))
	case has("could not be found"):
		return About("name", fmt.Errorf("no network called %s is in range", name))
	case has("timed out", "timeout expired", "did not answer", "took too long"):
		return errors.New("the network didn't respond. It may be too far away")
	}
	return err
}
