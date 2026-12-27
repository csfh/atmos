package daemon

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/wire"
)

// start runs a daemon with one metric that counts its reads, and returns its socket, the count
// and what Run returned.
func start(t *testing.T, d *Daemon, wide int) (string, *atomic.Int64, chan error) {
	t.Helper()
	dir, err := os.MkdirTemp("", "atmosd") // t.TempDir can pass the 108 bytes a socket path may have
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.RemoveAll(dir) })
	socket := filepath.Join(dir, "s")
	reads := &atomic.Int64{}
	d.Metrics = append(d.Metrics, metric.Metric{Name: "a.b", Kind: metric.KindTimeseries, Unit: metric.Count, When: metric.Every(5 * time.Millisecond), Keep: metric.LatestOnly(),
		Read: metric.Each(func(*metric.Host) (map[string]float64, error) {
			n := float64(reads.Add(1))
			out := map[string]float64{"n": n}
			for i := range wide {
				out[fmt.Sprintf("a-rather-long-key-%d", i)] = n
			}
			return out, nil
		})})
	ctx, stop := context.WithCancel(context.Background())
	ended := make(chan error, 1)
	stopped := make(chan struct{})
	go func() { ended <- d.Run(ctx, socket); close(stopped) }()
	t.Cleanup(func() { stop(); <-stopped })
	for range 500 {
		if _, err := os.Stat(socket); err == nil {
			return socket, reads, ended
		}
		time.Sleep(2 * time.Millisecond)
	}
	t.Fatal("no socket")
	return "", nil, nil
}

// client writes and shows messages as JSON, which reads better here.
type client struct {
	net.Conn
	in *bufio.Reader
}

func dial(t *testing.T, socket string) *client {
	t.Helper()
	conn, err := net.Dial("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { conn.Close() })
	return &client{conn, bufio.NewReader(conn)}
}

func (c *client) read() (map[string]any, error) {
	body, err := wire.Read(c.in)
	if err != nil {
		return nil, err
	}
	var out any
	err = wire.Decode(body, &out)
	message, _ := wire.Plain(out).(map[string]any)
	return message, err
}

func (c *client) next(t *testing.T) map[string]any {
	t.Helper()
	_ = c.SetReadDeadline(time.Now().Add(10 * time.Second)) // for a busy machine
	message, err := c.read()
	if err != nil {
		t.Fatalf("the connection ended: %v", err)
	}
	return message
}

func (c *client) ask(t *testing.T, text string) {
	t.Helper()
	body, err := wire.JSON(json.NewDecoder(strings.NewReader(text)))
	if err != nil {
		t.Fatal(err)
	}
	message, err := wire.Encode(body)
	if err != nil {
		t.Fatal(err)
	}
	_, _ = c.Write(message)
}

// reply sends a request and skips events until its answer.
func (c *client) reply(t *testing.T, body string) map[string]any {
	t.Helper()
	c.ask(t, body)
	for {
		if m := c.next(t); m["event"] == nil {
			return m
		}
	}
}

func TestTwoWindowsShareOneSetOfReadings(t *testing.T) {
	socket, reads, _ := start(t, &Daemon{}, 0)
	a, b := dial(t, socket), dial(t, socket)
	hello := a.next(t)
	if hello["event"] != "hello" || hello["result"].(map[string]any)["catalogue"] == "" {
		t.Fatalf("greeted with %v", hello)
	}
	watch := `{"id":1,"op":"metrics.watch","names":["a.b"]}`
	a.reply(t, watch)
	b.reply(t, watch)
	value := func(c *client) float64 {
		for {
			if m := c.next(t); m["event"] == "metric" {
				if v, ok := m["result"].(map[string]any)["values"].(map[string]any); ok {
					return v["n"].(float64)
				}
			}
		}
	}
	// Had each its own engine, both would count the same reads and the total would be double.
	va, vb := value(a), value(b)
	if n := float64(reads.Load()); va > n || vb > n || va < 1 || vb < 1 {
		t.Fatalf("a saw %v and b %v of %v reads", va, vb, n)
	}
	// Releasing in both stops the reading.
	a.reply(t, `{"op":"metrics.watch","names":[]}`)
	b.Close()
	time.Sleep(50 * time.Millisecond)
	n := reads.Load()
	time.Sleep(50 * time.Millisecond)
	if reads.Load() != n {
		t.Fatal("still reading with nobody watching")
	}
}

func TestRequests(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	got := c.reply(t, `{"id":7,"op":"metrics.get","names":["a.b"]}`)
	reading := got["result"].(map[string]any)["readings"].([]any)[0].(map[string]any)
	if got["id"] != 7.0 || reading["state"] != "ok" {
		t.Fatalf("get gave %v", got)
	}
	list := c.reply(t, `{"op":"metrics.list"}`)["result"].(map[string]any)["metrics"].([]any)
	if one := list[0].(map[string]any); one["name"] != "a.b" || one["kind"] != "timeseries" || one["unit"] != "count" || one["writable"] != false {
		t.Errorf("the list has %v", list)
	}
	if got := c.reply(t, `{"op":"metrics.refresh"}`); got["ok"] != true {
		t.Fatalf("refresh gave %v", got)
	}
	for body, code := range map[string]string{
		`{"op":"metrics.get","names":["x.y"]}`:           "bad_request",
		`{"op":"metrics.watch","names":["a.b","x.y"]}`:   "bad_request",
		`{"op":"metrics.history","names":["a.b"]}`:       "unavailable",
		`{"op":"settings.set","key":"gapsIn","value":1}`: "bad_request",
		`{"op":"actions.run","key":"x.y","value":[1]}`:   "bad_request",
		`"nonsense"`: "bad_request",
	} {
		if got := c.reply(t, body); got["ok"] != false || got["error"].(map[string]any)["code"] != code {
			t.Errorf("%s gave %v", body, got)
		}
	}
}

func TestAClientThatStopsReadingIsDropped(t *testing.T) {
	d := &Daemon{}
	socket, _, _ := start(t, d, 2000)
	stuck, fine := dial(t, socket), dial(t, socket)
	stuck.ask(t, `{"op":"metrics.watch","names":["a.b"]}`)
	fine.reply(t, `{"op":"metrics.watch","names":["a.b"]}`)
	connected := func() int {
		d.mu.Lock()
		defer d.mu.Unlock()
		return len(d.sessions)
	}
	// Far more than the socket buffer and backlog hold.
	for n := 0; connected() > 1; n++ {
		if n == 2000 {
			t.Fatal("still connected after 2000 readings")
		}
		fine.next(t)
	}
	fine.next(t) // the other one goes on
}

func TestOnlyOneDaemonHoldsASocket(t *testing.T) {
	socket := filepath.Join(t.TempDir(), "deeper", "s")
	first, err := Lock(socket)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Lock(socket); !errors.Is(err, ErrRunning) {
		t.Fatalf("a second gave %v", err)
	}
	first.Close()
	if again, err := Lock(socket); err != nil {
		t.Fatal(err)
	} else {
		again.Close()
	}
}

func ends(t *testing.T, ended chan error) error {
	t.Helper()
	select {
	case err := <-ended:
		return err
	case <-time.After(5 * time.Second):
		t.Fatal("still running")
		return nil
	}
}

func TestItStaysWithoutWindowsAndLeavesWithItsSocket(t *testing.T) {
	socket, _, ended := start(t, &Daemon{Pulse: 10 * time.Millisecond}, 0)
	c := dial(t, socket)
	for c.next(t)["event"] != "alive" {
	}
	c.Close()
	select {
	case err := <-ended:
		t.Fatalf("left with its last window: %v", err)
	case <-time.After(300 * time.Millisecond):
	}
	// As at logout. What another atmosd has put there is not ours to remove.
	if err := os.Remove(socket); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(socket, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := ends(t, ended); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(socket); err != nil {
		t.Fatal("removed another's socket")
	}
}

func TestItMakesWayForAWorkingBuildOnly(t *testing.T) {
	dir := t.TempDir()
	program := filepath.Join(dir, "atmosd")
	put := func(script string) {
		t.Helper()
		if err := os.WriteFile(program+".new", []byte(script), 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.Rename(program+".new", program); err != nil {
			t.Fatal(err)
		}
	}
	put("#!/bin/sh\nexit 0\n")
	socket, _, ended := start(t, &Daemon{Pulse: 10 * time.Millisecond, Program: program}, 0)
	c := dial(t, socket)
	put("#!/bin/sh\nexit 1\n")
	select {
	case err := <-ended:
		t.Fatalf("made way for a broken build: %v", err)
	case <-time.After(200 * time.Millisecond):
	}
	put("#!/bin/sh\nexit 0\n# newer\n")
	if err := ends(t, ended); !errors.Is(err, ErrRestart) {
		t.Fatalf("ended with %v", err)
	}
	told := false
	for message, err := c.read(); err == nil; message, err = c.read() {
		told = told || message["event"] == "restarting"
	}
	if !told {
		t.Error("the window wasn't told")
	}
}

func TestItStopsWhenAsked(t *testing.T) {
	socket, _, ended := start(t, &Daemon{}, 0)
	if got := dial(t, socket).reply(t, `{"op":"daemon.stop"}`); got["ok"] != true {
		t.Errorf("stopping gave %v", got)
	}
	if err := ends(t, ended); err != nil {
		t.Error(err)
	}
}

func TestHistoryIsServed(t *testing.T) {
	m := metric.Metric{Name: "a.b", Kind: metric.KindTimeseries, Unit: metric.Count, When: metric.Every(5 * time.Millisecond),
		Keep: metric.Record(20*time.Millisecond, time.Hour), Read: metric.One(func(*metric.Host) (float64, error) { return 7, nil })}
	store, err := metric.OpenStore(t.TempDir(), []metric.Metric{m})
	if err != nil {
		t.Fatal(err)
	}
	d := &Daemon{Store: store}
	// start fills in its own metric of the same name.
	socket, reads, _ := start(t, d, 0)
	c := dial(t, socket)
	if reads.Load() != 0 {
		t.Error("read a metric without a history in the background")
	}
	ask := fmt.Sprintf(`{"op":"metrics.history","names":["a.b"],"since":%d}`, time.Now().Add(-time.Hour).UnixMilli())
	history := c.reply(t, ask)["result"].(map[string]any)["history"].(map[string]any)
	if history["name"] != "a.b" || history["points"] == nil {
		t.Errorf("history gave %v", history)
	}
}

func TestASocketLeftByACrashIsReplaced(t *testing.T) {
	socket := filepath.Join(t.TempDir(), "s")
	if err := os.WriteFile(socket, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	ctx := t.Context()
	go func() { _ = (&Daemon{}).Run(ctx, socket) }()
	for range 500 {
		if conn, err := net.Dial("unix", socket); err == nil {
			conn.Close()
			return
		}
		time.Sleep(2 * time.Millisecond)
	}
	t.Fatal("never listened")
}

func TestWhatIsNotAMessageEndsTheConnection(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.next(t)
	fmt.Fprintln(c, `{"op":"version"}`) // as a window from before CBOR would
	_ = c.SetReadDeadline(time.Now().Add(10 * time.Second))
	if m, err := c.read(); err == nil {
		t.Errorf("answered with %v", m)
	}
	dial(t, socket).reply(t, `{"op":"version"}`)
}

// setting is a switch that is on trial when it changes.
func setting(on *atomic.Bool, fail error) metric.Metric {
	return metric.New(metric.Toggle{
		Name: "a.switch", On: metric.Every(time.Hour), Keep: metric.NoHistory, Trial: true,
		Read: func(*metric.Host) (bool, error) { return on.Load(), nil },
		Write: func(_ *metric.Host, v bool) error {
			if fail == nil {
				on.Store(v)
			}
			return fail
		},
	})
}

// change is the change that an answer tells of.
func change(answer map[string]any) map[string]any {
	result, _ := answer["result"].(map[string]any)
	made, _ := result["change"].(map[string]any)
	return made
}

func TestAChangeIsAnsweredAndTakenBackWhenItStops(t *testing.T) {
	var on atomic.Bool
	socket, _, ended := start(t, &Daemon{Metrics: []metric.Metric{setting(&on, nil)}}, 0)
	c := dial(t, socket)
	if got := c.reply(t, `{"id":4,"op":"metrics.set","key":"a.switch","value":"yes"}`); got["ok"] != false {
		t.Errorf("text for a switch gave %v", got)
	}
	got := c.reply(t, `{"id":5,"op":"metrics.set","key":"a.switch","value":true}`)
	if made := change(got); got["ok"] != true || got["id"] != 5.0 || made["was"] != "false" || made["now"] != "true" || made["until"] == nil || !on.Load() {
		t.Errorf("setting gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.keep","key":"1"}`)); got["id"] != "1" || got["until"] != nil {
		t.Errorf("keeping gave %v", got)
	}
	if got := c.reply(t, `{"op":"changes.keep"}`); got["ok"] != false {
		t.Errorf("keeping it again gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.undo"}`)); got["undone"] != true || got["next"] != "redo" || on.Load() {
		t.Errorf("undoing gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.redo","key":"1"}`)); got["undone"] != nil || got["until"] == nil || !on.Load() {
		t.Errorf("redoing gave %v", got)
	}
	c.reply(t, `{"op":"changes.keep"}`)
	c.reply(t, `{"op":"metrics.set","key":"a.switch","value":false}`)
	c.reply(t, `{"op":"daemon.stop"}`)
	if err := ends(t, ended); err != nil {
		t.Error(err)
	}
	if !on.Load() {
		t.Error("a change nobody kept outlived atmosd")
	}
}

// Undone at once, it is the change that was asked for just before, and not the one before that. What is set after that
// is set once it is undone, and stays.
func TestUndoingWaitsForTheChangeBefore(t *testing.T) {
	level := 1.0
	var mu sync.Mutex
	slow := metric.New(metric.Level{
		Name: "a.level", Unit: metric.Percent, Max: 100, Step: 1, On: metric.Every(time.Hour), Keep: metric.NoHistory,
		Read: func(*metric.Host) (float64, error) { mu.Lock(); defer mu.Unlock(); return level, nil },
		Write: func(_ *metric.Host, v float64) error {
			time.Sleep(50 * time.Millisecond)
			mu.Lock()
			defer mu.Unlock()
			level = v
			return nil
		},
	})
	socket, _, _ := start(t, &Daemon{Metrics: []metric.Metric{slow}}, 0)
	c := dial(t, socket)
	c.next(t) // the greeting
	c.ask(t, `{"id":1,"op":"metrics.set","key":"a.level","value":7}`)
	c.ask(t, `{"id":2,"op":"changes.undo"}`)
	c.ask(t, `{"id":3,"op":"changes.redo"}`)
	for id := 1.0; id <= 3; id++ {
		got := c.next(t)
		made := change(got)
		if got["id"] != id || made["was"] != "1" || made["now"] != "7" || (made["undone"] == true) != (id == 2) {
			t.Errorf("answer %v is %v", id, got)
		}
	}
	c.ask(t, `{"id":4,"op":"changes.undo"}`)
	c.ask(t, `{"id":5,"op":"metrics.set","key":"a.level","value":9}`)
	for id := 4.0; id <= 5; id++ {
		if got := c.next(t); got["id"] != id || id == 5 && change(got)["was"] != "1" {
			t.Errorf("answer %v is %v", id, got)
		}
	}
	if mu.Lock(); level != 9 {
		t.Errorf("it is %v", level)
	}
	mu.Unlock()
}

func TestARefusedChangeSaysWhy(t *testing.T) {
	var on atomic.Bool
	d := &Daemon{Metrics: []metric.Metric{setting(&on, fmt.Errorf("not you: %w", os.ErrPermission))}}
	socket, _, _ := start(t, d, 0)
	got := dial(t, socket).reply(t, `{"op":"metrics.set","key":"a.switch","value":true}`)
	if e, _ := got["error"].(map[string]any); e["code"] != "denied" || e["message"] != "not you: permission denied" || e["about"] != nil {
		t.Errorf("got %v", got)
	}
	// What was given is wrong here, and not the machine.
	got = dial(t, socket).reply(t, `{"op":"metrics.set","key":"a.switch","value":"loud"}`)
	if e, _ := got["error"].(map[string]any); e["about"] != "value" {
		t.Errorf("got %v", got)
	}
}
