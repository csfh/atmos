package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/csfh/atmos/backend/internal/daemon"
	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/server"
)

func main() {
	backend := flag.String("backend", "omarchy", "backend mode: omarchy or plain")
	root := flag.String("root", "", "fixture root directory")
	socket := flag.String("socket", "", "where daemon listens (default $XDG_RUNTIME_DIR/atmos/atmosd.sock)")
	state := flag.String("state", "", "where daemon keeps its history (default: no history)")
	flag.Parse()

	args := flag.Args()
	if len(args) == 0 {
		fmt.Fprintln(os.Stderr, "usage: atmosd [--backend omarchy|plain] [--root DIR] [--socket PATH] [--state DIR] <daemon|metrics|get NAME...|serve|request|snapshot|version>")
		os.Exit(2)
	}

	switch args[0] {
	case "daemon":
		if err := runDaemon(*backend, *root, *socket, *state); err != nil && !errors.Is(err, daemon.ErrRunning) {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	case "metrics":
		printJSON(metric.All())
		return
	case "get":
		if err := get(*root, args[1:]); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	}

	srv := server.New(*backend, *root)

	switch args[0] {
	case "version":
		fmt.Println(protocol.Version)
	case "snapshot":
		group := "all"
		if len(args) > 1 {
			group = args[1]
		}
		enc := json.NewEncoder(os.Stdout)
		enc.SetIndent("", "  ")
		_ = enc.Encode(srv.Snapshot(group))
	case "request":
		body, err := io.ReadAll(os.Stdin)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		var req protocol.Request
		if err := json.Unmarshal(body, &req); err != nil {
			env := protocol.Err(nil, protocol.DefaultPlatform(*backend), "bad_request", err.Error(), nil)
			_ = json.NewEncoder(os.Stdout).Encode(env)
			os.Exit(1)
		}
		env := srv.Handle(req)
		_ = json.NewEncoder(os.Stdout).Encode(env)
		if !env.OK {
			os.Exit(1)
		}
	case "serve":
		if err := srv.Serve(os.Stdin, os.Stdout); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
	default:
		fmt.Fprintf(os.Stderr, "unknown command: %s\n", args[0])
		os.Exit(2)
	}
}

// runDaemon serves metrics until it is told to stop. When a new build takes its place on disk it
// becomes that one, so collecting goes on without a window to start it.
func runDaemon(backend, root, socket, state string) error {
	if socket == "" {
		path, err := daemon.SocketPath()
		if err != nil {
			return err
		}
		socket = path
	}
	program, err := os.Executable()
	if err != nil {
		return err
	}
	lock, err := daemon.Lock(socket)
	if err != nil {
		return err
	}
	defer lock.Close()
	d := &daemon.Daemon{
		Metrics: metric.All(), Root: root, Platform: protocol.DefaultPlatform(backend), Program: program,
	}
	if state != "" {
		// Live readings don't need the history, so they go on without it.
		if d.Store, err = metric.OpenStore(state, d.Metrics); err != nil {
			fmt.Fprintln(os.Stderr, "atmosd: no history:", err)
			d.Store = metric.Unopened(err)
		}
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	err = d.Run(ctx, socket)
	if errors.Is(err, daemon.ErrReplaced) {
		return syscall.Exec(program, os.Args, os.Environ()) // which also lets go of the lock
	}
	return err
}

// get prints readings of the named metrics, or of all of them, without a daemon.
func get(root string, names []string) error {
	if len(names) == 0 {
		for _, m := range metric.All() {
			names = append(names, m.Name)
		}
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	engine := metric.NewEngine(metric.All(), root, nil)
	go engine.Run(ctx)
	readings, err := engine.Get(ctx, names)
	if err != nil {
		return err
	}
	printJSON(readings)
	return nil
}

func printJSON(v any) {
	enc := json.NewEncoder(os.Stdout)
	enc.SetIndent("", "  ")
	_ = enc.Encode(v)
}
