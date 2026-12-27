// Command atmosd reads and changes the machine for the window, the commands of atmos and coding agents.
package main

import (
	"errors"
	"flag"
	"fmt"
	"os"
	"time"

	"github.com/csfh/atmos/backend/internal/daemon"
	"github.com/csfh/atmos/backend/internal/mcp"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/metrics"
	"github.com/csfh/atmos/backend/internal/protocol"
)

func main() {
	root := flag.String("root", "", "fixture root directory")
	obliging := flag.Bool("obliging", false, "under a root, have every setting take what it is set to")
	socket := flag.String("socket", "", "where daemon listens (default $XDG_RUNTIME_DIR/atmos/atmosd.sock)")
	state := flag.String("state", "", "where daemon keeps its history (default: no history)")
	flag.Parse()
	if flag.NArg() == 0 {
		fmt.Fprintln(os.Stderr, "usage: atmosd [--root DIR [--obliging]] [--socket PATH] [--state DIR] <daemon|ask OP [JSON]|talk|mcp|mend|version>")
		os.Exit(2)
	}
	if err := run(machine{*root, *obliging}, *socket, *state, flag.Args()); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(on machine, socket, state string, args []string) error {
	switch args[0] {
	case "daemon":
		if err := runDaemon(on, socket, state); !errors.Is(err, daemon.ErrRunning) {
			return err
		}
		return nil
	case "talk":
		return talk(socket, os.Stdin, os.Stdout)
	case "ask":
		return askOnce(socket, args[1:])
	case "mcp":
		ask := func(op string, fields map[string]any) (any, error) { return askDaemon(socket, op, fields) }
		return mcp.Serve(os.Stdin, os.Stdout, protocol.Version, ask)
	case "mend": // run by `atmos install`
		said, err := metrics.Mend(metric.NewHost(on.root, time.Now()))
		if err == nil && said != "" {
			fmt.Println(said)
		}
		return err
	case "version":
		fmt.Println(protocol.Version)
		return nil
	default:
		return errors.New("unknown command: " + args[0])
	}
}
