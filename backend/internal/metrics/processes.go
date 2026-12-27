package metrics

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "system.processes", On: Every(3 * time.Second), Key: "pid",
		Columns: []Column{
			TextColumn("pid"), TextColumn("name"), TextColumn("user"), NumberColumn("cpu", Percent), NumberColumn("memory", Bytes),
			FlagColumn("own"), NumberColumn("parts", Count), TextColumn("app"), TextColumn("icon"),
			TextColumn("folder").Optional(), TextColumn("about").Optional(),
			// What a part of the desktop is for, and what else happens as it is ended.
			TextColumn("role").Optional(), TextColumn("ending").Optional(),
		},
		Read: new(workload).programs,
	})
	for name, signal := range map[string]string{"system.end_process": "-TERM", "system.kill_process": "-KILL"} {
		Offer(Action{Name: name, Takes: []Column{TextColumn("pid")}, Run: func(h *Host, a Args) (string, error) {
			pid, err := strconv.Atoi(a.Text("pid"))
			if err != nil || pid < 2 { // 1 is the system itself, and less is a group
				return "", fmt.Errorf("there is no process %q", a.Text("pid"))
			}
			if pid == os.Getpid() {
				return "", errors.New("Atmos needs this program to make changes. Use `atmos service stop` in a terminal")
			}
			// Asked to close, a program sees to its other processes itself, and may ask about unsaved work
			// first. Stopped at once, it can't.
			if signal == "-TERM" {
				return "The program was asked to close.", notEnded(h.Run("kill", signal, "--", strconv.Itoa(pid)))
			}
			parts := partsOf(h, strconv.Itoa(pid))
			if err := h.Run("kill", signal, "--", strconv.Itoa(pid)); err != nil || len(parts) == 0 {
				return "", notEnded(err)
			}
			// Most end with the first, and that one is gone is no error.
			_ = h.Run("kill", append([]string{signal, "--"}, parts...)...)
			return "", nil
		}})
	}
}

// notEnded says why a program was not ended, in plain words where kill has its own.
func notEnded(err error) error {
	switch {
	case err == nil:
		return nil
	case strings.Contains(err.Error(), "No such process"):
		return errors.New("this program has already ended")
	case strings.Contains(err.Error(), "Operation not permitted"):
		return errors.New("this program belongs to another user")
	}
	return err
}
