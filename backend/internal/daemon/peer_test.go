package daemon

import (
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"testing"
)

// The part of a client is played by another process of this test, from a file of its own.
func TestAClientHearsThatItsProgramWasReplaced(t *testing.T) {
	if socket := os.Getenv("ATMOS_TEST_CLIENT"); socket != "" {
		_, _ = io.ReadAll(os.Stdin) // until its file is as the test wants it
		if c := dial(t, socket); c.next(t)["result"].(map[string]any)["replaced"] == true {
			os.Exit(7)
		}
		os.Exit(0)
	}
	socket, _, _ := start(t, &Daemon{}, 0)
	own, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	install := func(program string) {
		t.Helper()
		if out, err := exec.Command("install", own, program).CombinedOutput(); err != nil {
			t.Fatalf("%v: %s", err, out)
		}
	}
	for name, does := range map[string]struct {
		to   func(program string)
		said int
	}{
		"left alone": {func(string) {}, 0},
		"removed":    {func(program string) { _ = os.Remove(program) }, 0},
		"replaced":   {func(program string) { _ = os.Remove(program); install(program) }, 7},
	} {
		program := filepath.Join(t.TempDir(), "client")
		install(program)
		client := exec.Command(program, "-test.run", t.Name())
		client.Env = append(os.Environ(), "ATMOS_TEST_CLIENT="+socket)
		waits, err := client.StdinPipe()
		if err != nil {
			t.Fatal(err)
		}
		if err := client.Start(); err != nil {
			t.Fatal(err)
		}
		does.to(program)
		waits.Close()
		_ = client.Wait()
		if got := client.ProcessState.ExitCode(); got != does.said {
			t.Errorf("%s: it ended with %d, not %d", name, got, does.said)
		}
	}
}
