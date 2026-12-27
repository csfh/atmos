package metrics

import (
	"errors"
	"fmt"
	"path/filepath"
	"regexp"
	"time"

	_ "embed"
	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// Omarchy has no unattended updates, because each one asks for the password. With this it is
	// asked for once, to allow all of them.
	Register(Toggle{
		Name: "system.automatic_updates", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			return h.Exists("/etc/systemd/system/timers.target.wants/atmos-update.timer"), nil
		},
		Write: updateByItself,
	})
}

// updateScript does the work of the service. It also sets that up, and removes all of it.
const updateScript = "/usr/local/lib/atmos-update"

//go:embed atmos-update.sh
var updateText string

var userName = regexp.MustCompile(`^[a-z_][a-z0-9_-]*$`)

func updateByItself(h *Host, on bool) error {
	if !on {
		return unnamed(h.Admin(updateScript, "remove"), filepath.Base(updateScript))
	}
	if !h.Has("checkupdates") {
		return errors.New("checkupdates, from pacman-contrib, is not installed")
	}
	account, err := passwd(h)
	if err != nil {
		return err
	}
	if !userName.MatchString(account[0]) {
		return fmt.Errorf("%q is not a name a service can run as", account[0])
	}
	const setUp = `mkdir -p "${1%/*}" && cat > "$1" && chmod 755 "$1" && "$1" install "$2"`
	return asRoot(h, setUp, updateText, updateScript, account[0])
}
