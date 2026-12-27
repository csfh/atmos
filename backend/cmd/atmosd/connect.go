package main

import (
	"net"

	"github.com/csfh/atmos/backend/internal/daemon"
)

// socketAt is where atmosd listens, unless another place was given.
func socketAt(given string) (string, error) {
	if given != "" {
		return given, nil
	}
	return daemon.SocketPath()
}

func dial(socket string) (net.Conn, error) {
	path, err := socketAt(socket)
	if err != nil {
		return nil, err
	}
	return net.Dial("unix", path)
}
