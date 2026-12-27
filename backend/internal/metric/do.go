package metric

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

const (
	// changeWithin is how long a command that changes something may take.
	changeWithin = 20 * time.Second
	// adminWithin leaves time to find and type a password.
	adminWithin = 3 * time.Minute
)

// Do is a command that changes something.
type Do struct {
	Name string
	Args []string
	// Input is what it reads. Secrets go here: arguments can be seen by every user.
	Input string
	// Admin runs it as root, once the desktop has asked for the password.
	Admin bool
	// Within replaces the usual time limit.
	Within time.Duration
}

func (d Do) line() string {
	line := strings.Join(append([]string{d.Name}, d.Args...), " ")
	if d.Admin {
		return "admin " + line
	}
	return line
}

// Run runs a command that changes something.
func (h *Host) Run(name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args})
	return err
}

// Admin runs a command as root. The desktop asks for the password.
func (h *Host) Admin(name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Admin: true})
	return err
}

// Do runs a command and returns what it printed. Unlike Command it runs every time.
//
// Under a test root nothing runs: the line is added to the file did, and what is in
// effects/<line> is copied over the root. An empty file there takes the one of the root away.
func (h *Host) Do(d Do) (string, error) {
	if h.root != "" {
		if !d.Admin { // what programs are given can be a picture
			d.Input = ""
		}
		return h.pretend(d.line(), d.Input)
	}
	if h.engine != nil {
		defer h.engine.kept.forget()
	}
	if d.Within == 0 {
		d.Within = changeWithin
	}
	if d.Admin {
		d.Within = adminWithin
		full, err := program(d.Name)
		if err != nil {
			return "", err
		}
		d.Name, d.Args = "pkexec", append([]string{full}, d.Args...)
	}
	return h.run(d)
}

func (h *Host) run(d Do) (string, error) {
	file, err := program(d.Name)
	if err != nil {
		return "", err
	}
	until := h.until
	switch {
	case until != nil:
	case h.engine != nil && d.Name == "pkexec":
		// Once the password was given it belongs to the administrator, and isn't ended by this.
		until = h.engine.prompts
	default:
		until = context.Background()
	}
	ctx, cancel := context.WithTimeout(until, d.Within)
	defer cancel()
	cmd := exec.CommandContext(ctx, file, d.Args...)
	cmd.Env = session.environment()
	cmd.Dir = "/"
	cmd.Stdin = strings.NewReader(d.Input)
	cmd.WaitDelay = 100 * time.Millisecond
	var out, problem bytes.Buffer
	cmd.Stdout, cmd.Stderr = &out, &problem
	err = cmd.Run()
	switch {
	case err == nil, errors.Is(err, exec.ErrWaitDelay):
		// What it started may keep the output open after it has ended well.
		return out.String(), nil
	case until.Err() != nil:
		return "", until.Err()
	}
	// Who is asked for the password wants to know of what they allowed.
	name := d.Name
	if name == "pkexec" && len(d.Args) > 0 {
		name = filepath.Base(d.Args[0])
	}
	if ctx.Err() != nil {
		return "", fmt.Errorf("%s did not answer", name)
	}
	var exit *exec.ExitError
	if !errors.As(err, &exit) {
		return "", fmt.Errorf("%s: %w", name, err)
	}
	if d.Name == "pkexec" {
		switch exit.ExitCode() {
		case 126:
			return "", ErrDismissed
		case 127:
			return "", ErrNotAllowed
		}
	}
	return "", refused(exit, name, problem.String(), out.String())
}
