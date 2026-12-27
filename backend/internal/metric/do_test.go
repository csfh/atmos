package metric

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

// atmosd ends with the session, and a prompt that nobody sees any more must not hold it up.
func TestAPromptEndsWithAtmosd(t *testing.T) {
	bin := t.TempDir()
	if err := os.WriteFile(filepath.Join(bin, "pkexec"), []byte("#!/bin/sh\nexec /usr/bin/sleep 60\n"), 0o700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("PATH", bin+":"+os.Getenv("PATH"))
	e := NewEngine(nil, t.TempDir(), nil)
	ctx, stop := context.WithCancel(context.Background())
	time.AfterFunc(50*time.Millisecond, stop)
	go e.Run(ctx)
	began := time.Now()
	_, err := e.host(began).run(Do{Name: "pkexec", Args: []string{"/usr/bin/true"}, Within: time.Minute})
	if !errors.Is(err, context.Canceled) || time.Since(began) > 10*time.Second {
		t.Errorf("after %v: %v", time.Since(began), err)
	}
}

func TestRunSaysWhyItFailed(t *testing.T) {
	_, err := (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "echo first >&2; echo the reason >&2; exit 3"}, Within: time.Second})
	wants(t, err, "sh: the reason")
	_, err = (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "sleep 5"}, Within: 50 * time.Millisecond})
	wants(t, err, "did not answer")
	_, err = (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "exit 3"}, Within: time.Second})
	wants(t, err, "sh failed without giving a reason (exit status 3)")
	_, err = (&Host{}).run(Do{Name: "no-such-program", Within: time.Second})
	wants(t, err, "not installed")
	out, err := (&Host{}).run(Do{Name: "cat", Input: "secret", Within: time.Second})
	if out != "secret" || err != nil {
		t.Errorf("%q %v", out, err)
	}
}
