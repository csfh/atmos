package main

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"time"

	"github.com/csfh/atmos/backend/internal/daemon"
	"github.com/csfh/atmos/backend/internal/mcp"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/metrics"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/wire"
)

func main() {
	root := flag.String("root", "", "fixture root directory")
	socket := flag.String("socket", "", "where daemon listens (default $XDG_RUNTIME_DIR/atmos/atmosd.sock)")
	state := flag.String("state", "", "where daemon keeps its history (default: no history)")
	flag.Parse()

	args := flag.Args()
	if len(args) == 0 {
		fmt.Fprintln(os.Stderr, "usage: atmosd [--root DIR] [--socket PATH] [--state DIR] <daemon|metrics|get NAME...|talk|ask OP [JSON]|mcp|mend|version>")
		os.Exit(2)
	}

	switch args[0] {
	case "daemon":
		if err := runDaemon(*root, *socket, *state); err != nil && !errors.Is(err, daemon.ErrRunning) {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	case "metrics":
		printJSON(metric.All())
		return
	case "talk":
		if err := talk(*socket, os.Stdin, os.Stdout); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	case "ask":
		if err := askOnce(*socket, args[1:]); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	case "mcp":
		ask := func(op string, fields map[string]any) (any, error) { return askDaemon(*socket, op, fields) }
		if err := mcp.Serve(os.Stdin, os.Stdout, protocol.Version, ask); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	case "mend": // run by `atmos install`
		said, err := metrics.Mend(metric.NewHost(*root, time.Now()))
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		if said != "" {
			fmt.Println(said)
		}
		return
	case "version":
		fmt.Println(protocol.Version)
		return
	case "get":
		if err := get(*root, args[1:]); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	}

	fmt.Fprintf(os.Stderr, "unknown command: %s\n", args[0])
	os.Exit(2)
}

// runDaemon serves metrics until it is told to stop. When a new build takes its place on disk it
// becomes that one, so collecting goes on without a window to start it.
func runDaemon(root, socket, state string) error {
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
		Metrics: metric.All(), Duties: metric.Duties(), Root: root, Program: program,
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

func dial(socket string) (net.Conn, error) {
	if socket == "" {
		path, err := daemon.SocketPath()
		if err != nil {
			return nil, err
		}
		socket = path
	}
	return net.Dial("unix", socket)
}

// askDaemon asks the running atmosd one thing.
func askDaemon(socket, op string, fields map[string]any) (any, error) {
	conn, err := dial(socket)
	if err != nil {
		return nil, errors.New("Atmos is not running. Start it with `atmos service start`")
	}
	defer conn.Close()
	fields["id"], fields["op"] = 1, op
	message, err := wire.Encode(fields)
	if err != nil {
		return nil, err
	}
	if _, err := conn.Write(message); err != nil {
		return nil, err
	}
	var answer struct {
		Event  string `json:"event"`
		OK     bool   `json:"ok"`
		Result any    `json:"result"`
		Error  struct {
			Message string `json:"message"`
		} `json:"error"`
	}
	for messages, first := bufio.NewReader(conn), true; first || answer.Event != ""; first = false {
		answer.Event = ""
		body, err := wire.Read(messages) // atmosd says hello first
		if err != nil {
			return nil, fmt.Errorf("atmosd hung up: %w", err)
		}
		if err := wire.Decode(body, &answer); err != nil {
			return nil, err
		}
	}
	if !answer.OK {
		return nil, errors.New(answer.Error.Message)
	}
	return wire.Plain(answer.Result), nil
}

// askOnce sends one request, such as metrics.set '{"key": "audio.muted", "value": true}'.
func askOnce(socket string, args []string) error {
	fields := map[string]any{}
	switch len(args) {
	case 1:
	case 2:
		v, err := wire.JSON(json.NewDecoder(strings.NewReader(args[1])))
		if err != nil {
			return err
		}
		given, ok := v.(map[string]any)
		if !ok {
			return errors.New("the fields go in a JSON object")
		}
		fields = given
	default:
		return errors.New("usage: atmosd ask OP [JSON]")
	}
	result, err := askDaemon(socket, args[0], fields)
	if err == nil {
		printJSON(result)
	}
	return err
}

// talk shows a conversation with the running atmosd as text: requests go in as lines of JSON, and
// whatever it sends comes out as such. It goes on after the last request until atmosd hangs up or
// somebody interrupts.
func talk(socket string, in io.Reader, out io.Writer) error {
	conn, err := dial(socket)
	if err != nil {
		return err
	}
	defer conn.Close()
	go func() {
		requests := json.NewDecoder(in)
		for {
			request, err := wire.JSON(requests)
			if err != nil {
				if !errors.Is(err, io.EOF) {
					fmt.Fprintln(os.Stderr, err)
				}
				return
			}
			message, err := wire.Encode(request)
			if err == nil {
				_, err = conn.Write(message)
			}
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				return
			}
		}
	}()
	lines := json.NewEncoder(out)
	messages := bufio.NewReader(conn)
	for {
		body, err := wire.Read(messages)
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		var message any
		if err := wire.Decode(body, &message); err != nil {
			return err
		}
		if err := lines.Encode(wire.Plain(message)); err != nil {
			return err
		}
	}
}

func printJSON(v any) {
	enc := json.NewEncoder(os.Stdout)
	enc.SetIndent("", "  ")
	_ = enc.Encode(v)
}
