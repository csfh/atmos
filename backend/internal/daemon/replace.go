package daemon

import (
	"context"
	"errors"
	"net"
	"os"
	"os/exec"
	"time"
)

// ErrRestart means that atmosd is to start again: a client asked for it, or another build took its place on disk.
var ErrRestart = errors.New("atmosd is to start again")

// pulse is how often clients hear that atmosd is alive, and how often it looks whether it
// has been replaced or its socket is gone.
const pulse = 5 * time.Second

// watchOver ends a daemon that nobody could reach or that should be a newer one. As long as it is neither, clients
// hear that it is there, and so does systemd once the engine answers: one that hangs is started again.
func (d *Daemon) watchOver(ctx context.Context, stop context.CancelCauseFunc, ln *net.UnixListener, socket string) {
	program, _ := os.Stat(d.Program)
	own, _ := os.Lstat(socket)
	every := d.Pulse
	if every == 0 {
		every = pulse
	}
	tick := time.NewTicker(every)
	defer tick.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-tick.C:
		}
		if now, err := os.Lstat(socket); err != nil || !os.SameFile(own, now) {
			ln.SetUnlinkOnClose(false) // what is there now is somebody else's
			stop(nil)
			return
		}
		if program != nil && replaced(d.Program, program) {
			d.restart()
			return
		}
		d.broadcast("alive")
		d.engine.Answers()
		tellSystemd()
	}
}

// restart ends Run, for its caller to begin anew. Clients know that atmosd will be right back.
func (d *Daemon) restart() {
	d.broadcast("restarting")
	d.stop(ErrRestart)
}

// replaced is whether another build that works has taken the program's place.
func replaced(path string, was os.FileInfo) bool {
	now, err := os.Stat(path)
	if err != nil || os.SameFile(was, now) && was.ModTime().Equal(now.ModTime()) {
		return false
	}
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	return exec.CommandContext(ctx, path, "version").Run() == nil
}
