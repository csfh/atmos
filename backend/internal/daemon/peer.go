package daemon

import (
	"fmt"
	"net"
	"os"
	"strings"
	"syscall"
)

// peerReplaced is whether another file was put in the place of the program at the other end since that was started, as an
// install does.
func peerReplaced(conn net.Conn) bool {
	program, gone := strings.CutSuffix(programOf(conn), " (deleted)")
	if !gone {
		return false
	}
	file, err := os.Stat(program)
	return err == nil && file.Mode().IsRegular()
}

// programOf is the file that the program at the other end runs from, or "" for one that can't be seen from here.
func programOf(conn net.Conn) string {
	socket, ok := conn.(*net.UnixConn)
	if !ok {
		return ""
	}
	raw, err := socket.SyscallConn()
	if err != nil {
		return ""
	}
	var peer *syscall.Ucred
	_ = raw.Control(func(fd uintptr) {
		peer, _ = syscall.GetsockoptUcred(int(fd), syscall.SOL_SOCKET, syscall.SO_PEERCRED)
	})
	if peer == nil {
		return ""
	}
	program, _ := os.Readlink(fmt.Sprintf("/proc/%d/exe", peer.Pid))
	return program
}
