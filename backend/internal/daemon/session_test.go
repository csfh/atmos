package daemon

import (
	"fmt"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/protocol"
)

func TestTwoWindowsShareOneSetOfReadings(t *testing.T) {
	socket, reads, _ := start(t, &Daemon{}, 0)
	a, b := dial(t, socket), dial(t, socket)
	hello := a.next(t)
	if hello["event"] != "hello" || hello["result"].(map[string]any)["dialect"] != protocol.Dialect {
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
