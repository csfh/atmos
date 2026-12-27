package daemon

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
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
