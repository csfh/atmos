package daemon

import (
	"net"
	"os"
)

// tellSystemd says that atmosd is well. The unit has a watchdog, so one that hangs, which can't say so, is started
// again. Elsewhere nobody listens.
func tellSystemd() {
	to := os.Getenv("NOTIFY_SOCKET")
	if to == "" {
		return
	}
	conn, err := net.DialUnix("unixgram", nil, &net.UnixAddr{Name: to, Net: "unixgram"})
	if err != nil {
		return
	}
	defer conn.Close()
	_, _ = conn.Write([]byte("WATCHDOG=1"))
}
