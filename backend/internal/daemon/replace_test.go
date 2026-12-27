package daemon

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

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

func TestAClientCanHaveItRestart(t *testing.T) {
	socket, _, ended := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.ask(t, `{"id":1,"op":"daemon.restart"}`)
	c.event(t, "restarting")
	if err := ends(t, ended); !errors.Is(err, ErrRestart) {
		t.Errorf("it ended with %v", err)
	}
}
