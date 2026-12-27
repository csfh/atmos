package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// What wouldn't run as it is, or would take the place of another, isn't added.
func TestOnlyScriptsThatRunAreAdded(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	write := func(name, text string) {
		at := filepath.Join(root, h.Home(name))
		if err := os.MkdirAll(filepath.Dir(at), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(at, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for name, text := range map[string]string{
		"plain": "echo hi\n", "bash.sh": "#!/bin/bash\n", "env.sh": "#!/usr/bin/env -S bash -e\n", "posix": "#! /bin/sh\n",
		"snake.py": "#!/usr/bin/env python3\n", "fish": "#!/usr/bin/fish\n", "program": "\x7fELF\x00", "off.sample": "echo\n", ".hidden": "echo\n",
		"taken": "echo\n", ".config/omarchy/hooks/theme-set.d/taken.sample": "echo\n",
	} {
		write(name, text)
	}
	for name, why := range map[string]string{
		"plain": "", "bash.sh": "", "env.sh": "", "posix": "", "snake.py": "for python3", "fish": "for fish", "program": "isn't a script",
		"off.sample": "another name", ".hidden": "another name", "taken": "already exists", "none": "no such file",
	} {
		_, err := h.Fresh().Act("hooks.add", metric.Args{"event": "theme-set", "file": "~/" + name})
		if (err == nil) != (why == "") || err != nil && !strings.Contains(err.Error(), why) {
			t.Errorf("%s: %v", name, err)
		}
	}
}

func TestHooksAreCalledByTheirFiles(t *testing.T) {
	for file, want := range map[string]string{
		"show": "Show", "20-show.sh": "Show", "10-turn_the-lamp.hook": "Turn the lamp", "2fa": "2fa", "7": "7", "10-": "10", "éclair": "Éclair", "": "",
		"--x.sh": "X", "-": "-",
	} {
		if got := hookTitle(file); got != want {
			t.Errorf("%q: %q, not %q", file, got, want)
		}
	}
}
