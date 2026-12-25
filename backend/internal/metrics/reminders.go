package metrics

import (
	"errors"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy keeps each reminder as a timer of systemd, and its message in a file with the same name.
var reminderUnit = regexp.MustCompile(`^omarchy-reminder-\d+m-\d+$`)

// longestReminder is a day: none outlives the session.
const longestReminder = 24 * 60

func init() {
	Register(Table{
		Name: "notifications.reminders", On: Every(5 * time.Second), Key: "unit",
		Columns: []Column{TextColumn("unit"), TextColumn("message"), NumberColumn("left", Seconds)},
		Read:    reminders,
	})
	Offer(Action{Name: "notifications.add_reminder", Takes: []Column{TextColumn("minutes"), TextColumn("message").Optional()}, Run: addReminder})
	Offer(Action{Name: "notifications.cancel_reminder", Takes: []Column{TextColumn("unit")}, Run: cancelReminder})
}

// reminders are those that wait, the next one first.
func reminders(h *Host) ([]Row, error) {
	var all struct {
		Reminders []struct {
			Unit  string  `json:"unit"`
			Label string  `json:"label"`
			Left  float64 `json:"remainingSeconds"`
		} `json:"reminders"`
	}
	if err := askJSON(h, &all, "omarchy-reminder", "show", "--json"); err != nil {
		return nil, err
	}
	rows := []Row{}
	for _, r := range all.Reminders {
		// In whole minutes, as it was set, it changes no more often than somebody would look.
		rows = append(rows, Row{"unit": r.Unit, "message": r.Label, "left": math.Ceil(r.Left/60) * 60})
	}
	return rows, nil
}

func addReminder(h *Host, a Args) (string, error) {
	minutes, err := strconv.Atoi(a.Text("minutes"))
	if err != nil || minutes < 1 || minutes > longestReminder {
		return "", errors.New("the minutes must be a whole number from 1 to 1440")
	}
	run := []string{strconv.Itoa(minutes)}
	if message := a.Text("message"); message != "" {
		run = append(run, message)
	}
	return "", h.Run("omarchy-reminder", run...)
}

// cancelReminder ends one. Omarchy itself can only end all of them.
func cancelReminder(h *Host, a Args) (string, error) {
	unit := a.Text("unit")
	if !reminderUnit.MatchString(unit) {
		return "", errors.New("that is not a reminder")
	}
	if err := h.Run("systemctl", "--user", "stop", unit+".timer"); err != nil {
		return "", err
	}
	_ = os.Remove(h.Path(filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "omarchy-reminders", unit+".message")))
	// The bar shows that there are some. Without it there is nothing to tell.
	_ = h.Run("omarchy-shell", "-q", "omarchy.indicators", "refresh")
	return "", nil
}
