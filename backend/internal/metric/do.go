package metric

import (
	"bytes"
	"cmp"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"syscall"
	"time"
	"unicode"
	"unicode/utf8"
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

// ErrDismissed is that somebody closed what asked them for something, such as their password or a file. They know, so
// it is no failure to tell them of.
var ErrDismissed = errors.New("it was called off")

// ErrNotAllowed is that the password was wrong, or that there is no way to ask for it.
var ErrNotAllowed error = notAllowed{}

type notAllowed struct{}

func (notAllowed) Error() string        { return "permission was not given" }
func (notAllowed) Is(target error) bool { return target == fs.ErrPermission }

// Launch starts a program that outlives atmosd, such as a terminal.
func (h *Host) Launch(name string, args ...string) error {
	return h.LaunchWith(nil, name, args...)
}

// LaunchWith is Launch with NAME=value variables that only the program sees.
func (h *Host) LaunchWith(variables []string, name string, args ...string) error {
	// Without the property all that the program leaves behind is ended with it: the app that gtk-launch opens, or
	// what holds the clipboard.
	run := []string{"--user", "--quiet", "--collect", "--property=ExitType=cgroup"}
	for _, v := range variables {
		run = append(run, "--setenv="+v)
	}
	return h.Run("systemd-run", append(append(run, "--", name), args...)...)
}

// Has is whether a program is installed.
func (h *Host) Has(name string) bool {
	if h.root != "" {
		return h.Exists("/usr/bin/" + name)
	}
	_, err := program(name)
	return err == nil
}

// program is where one is installed. It is looked for as in the session, whose PATH can be longer than that of atmosd.
func program(name string) (string, error) {
	for _, line := range session.environment() {
		path, ok := strings.CutPrefix(line, "PATH=")
		if !ok {
			continue
		}
		for _, dir := range filepath.SplitList(path) {
			file := filepath.Join(dir, name)
			if info, err := os.Stat(file); err == nil && info.Mode().IsRegular() && info.Mode()&0o111 != 0 {
				return file, nil
			}
		}
	}
	return "", Absent(name + " is not installed")
}

// Environment is what programs of the user's session are started with, as NAME=value.
func (h *Host) Environment() []string {
	if h.root != "" {
		text, _ := h.Text("/environment")
		return strings.Fields(text)
	}
	return session.environment()
}

func (h *Host) pretend(line, input string) (string, error) {
	root := filepath.Join("/", h.root)
	did, err := os.OpenFile(filepath.Join(root, "did"), os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600)
	if err != nil {
		return "", err
	}
	defer did.Close()
	if _, err := fmt.Fprintln(did, line); err != nil {
		return "", err
	}
	for l := range strings.Lines(input) {
		if _, err := fmt.Fprintln(did, "  < "+strings.TrimRight(l, "\n")); err != nil {
			return "", err
		}
	}
	effects := filepath.Join(root, "effects", strings.ReplaceAll(strings.TrimSpace(line), "/", "_"))
	err = filepath.WalkDir(effects, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		rel, _ := filepath.Rel(effects, path)
		if len(data) == 0 {
			return os.Remove(filepath.Join(root, rel))
		}
		return Replace(filepath.Join(root, rel), data, 0o644)
	})
	if errors.Is(err, fs.ErrNotExist) || errors.Is(err, syscall.ENAMETOOLONG) { // one that long has no effects there
		err = nil
	}
	return "", err
}

// Did is what a test root was asked to run.
func (h *Host) Did() []string {
	data, _ := os.ReadFile(filepath.Join("/", h.root, "did"))
	return strings.Split(strings.TrimSpace(string(data)), "\n")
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

// refusal is the error of a program that ran to its end, which for some is how they say no.
type refusal struct{ error }

// Refused is whether an error is such a no, and not that the program couldn't be asked.
func Refused(err error) bool {
	var no refusal
	return errors.As(err, &no)
}

// refused is why a program failed: the last of what it printed, where problems belong or else anywhere.
func refused(exit *exec.ExitError, name, problem, out string) error {
	reason := cmp.Or(complaint(name, problem), complaint(name, out), fmt.Sprintf("%s failed without giving a reason (%s)", name, exit))
	// One that was stopped from outside has no exit code.
	if exit.ExitCode() > 0 {
		return refusal{errors.New(reason)}
	}
	return errors.New(reason)
}

var (
	// terminal matches what colors text in a terminal, or moves in it.
	terminal = regexp.MustCompile(`\x1b(\[[0-9;?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\)|[@-Z\\-_])`)
	// loud begins what programs say when they fail.
	loud = regexp.MustCompile(`^(?i:(fatal )?error|failed|fatal):\s+`)
	// aside says where to read more, or what else to try, after the reason.
	aside   = regexp.MustCompile(`^(Hint: |See .* for details\.?$|To force a start use )`)
	seeAlso = regexp.MustCompile(`(\.) See .* for details\.?$`)
)

// complaint is the last line that a program printed, for people to read. A sentence stands for
// itself; anything else follows the name of the program. nmcli and systemctl end with where to read
// more, which is not the reason.
func complaint(name, printed string) string {
	text := ""
	for l := range strings.Lines(terminal.ReplaceAllString(printed, "")) {
		// What follows a lone \r was written over the line.
		l = strings.TrimSpace(l)
		l = l[strings.LastIndexByte(l, '\r')+1:]
		l = strings.TrimSpace(strings.Map(func(r rune) rune {
			if unicode.IsControl(r) {
				return ' '
			}
			return r
		}, l))
		if l != "" && (text == "" || !aside.MatchString(l)) {
			text = seeAlso.ReplaceAllString(l, "$1")
		}
	}
	text = strings.TrimSpace(strings.TrimPrefix(text, name+":"))
	if rest := loud.ReplaceAllString(text, ""); rest != "" {
		text = rest
	}
	if text == "" {
		return ""
	}
	if first, _ := utf8.DecodeRuneInString(text); unicode.IsUpper(first) && strings.Count(text, " ") >= 2 {
		return text
	}
	return name + ": " + text
}

// desktop is the environment of the user's session. atmosd starts at login, before the session
// has put its own things in it, and can outlive one session and see the next.
type desktop struct {
	mu   sync.Mutex
	read time.Time
	env  []string
	// made is what a test has in its place.
	made []string
}

var session desktop

func (s *desktop) environment() []string {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.made != nil {
		return s.made
	}
	if s.env != nil && time.Since(s.read) < 10*time.Second {
		return s.env
	}
	found := map[string]string{}
	add := func(line string) {
		if name, value, ok := strings.Cut(line, "="); ok {
			found[name] = value
		}
	}
	for _, line := range os.Environ() {
		add(line)
	}
	ctx, cancel := context.WithTimeout(context.Background(), askWithin)
	defer cancel()
	// As JSON, because the plain form is quoted for a shell.
	out, err := exec.CommandContext(ctx, "busctl", "--user", "--json=short", "get-property", "org.freedesktop.systemd1",
		"/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager", "Environment").Output()
	var manager struct{ Data []string }
	if err == nil && json.Unmarshal(out, &manager) == nil {
		for _, line := range manager.Data {
			add(line)
		}
	}
	if signature, wayland, _ := hyprland(); signature != "" {
		found["HYPRLAND_INSTANCE_SIGNATURE"] = signature
		if wayland != "" {
			found["WAYLAND_DISPLAY"] = wayland
		}
	}
	if found["OMARCHY_PATH"] == "" {
		found["OMARCHY_PATH"] = "/usr/share/omarchy"
	}
	bin := found["OMARCHY_PATH"] + "/bin"
	if !strings.Contains(":"+found["PATH"]+":", ":"+bin+":") {
		found["PATH"] += ":" + bin
	}
	found["LC_ALL"] = "C.UTF-8"
	// With these systemd watches over atmosd, and over nothing that atmosd starts.
	for _, name := range []string{"NOTIFY_SOCKET", "WATCHDOG_USEC", "WATCHDOG_PID"} {
		delete(found, name)
	}
	s.env = s.env[:0:0]
	for name, value := range found {
		s.env = append(s.env, name+"="+value)
	}
	s.read = time.Now()
	return s.env
}

// hyprland finds the running one: the latest whose process still exists.
func hyprland() (signature, wayland, process string) {
	dir := filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "hypr")
	var latest time.Time
	entries, _ := os.ReadDir(dir)
	for _, e := range entries {
		lock, err := os.ReadFile(filepath.Join(dir, e.Name(), "hyprland.lock"))
		if err != nil {
			continue
		}
		pid, display, _ := strings.Cut(strings.TrimSpace(string(lock)), "\n")
		info, err := os.Stat(filepath.Join("/proc", pid))
		if err != nil || pid == "" || info.ModTime().Before(latest) {
			continue
		}
		latest, signature, wayland, process = info.ModTime(), e.Name(), strings.TrimSpace(display), pid
	}
	return signature, wayland, process
}

// HyprlandProcess is the number of its process, or "" if it doesn't run. Under a test root it is in hyprland.lock.
func (h *Host) HyprlandProcess() string {
	if h.root != "" {
		lock, _ := h.File("/hyprland.lock")
		pid, _, _ := strings.Cut(string(lock), "\n")
		return pid
	}
	_, _, pid := hyprland()
	return pid
}

// Hyprland asks the compositor something and fills into with its JSON, or with its text when into
// is a *string. Under a test root the answers are in hyprland.json, by request.
func (h *Host) Hyprland(request string, into any) error {
	data, err := ask(h, "hyprland "+request, func() ([]byte, error) {
		if h.root != "" {
			var all map[string]json.RawMessage
			data, err := h.File("/hyprland.json")
			if err == nil {
				err = json.Unmarshal(data, &all)
			}
			if err == nil && all[request] == nil {
				err = fmt.Errorf("hyprland.json has no %q", request)
			}
			return all[request], err
		}
		prefix := "j/"
		if _, text := into.(*string); text {
			prefix = "/"
		}
		return askHyprland(prefix + request)
	})
	if err != nil {
		return err
	}
	if text, ok := into.(*string); ok {
		if h.root != "" {
			return json.Unmarshal(data, text)
		}
		*text = string(data)
		return nil
	}
	if err := json.Unmarshal(data, into); err != nil {
		return fmt.Errorf("Hyprland gave an unexpected answer: %q", strings.TrimSpace(string(data)))
	}
	return nil
}

// asking holds as many as may ask Hyprland at once. A page of settings asks for more than the ten that can wait for
// it, and other programs need some of those places.
var asking = make(chan struct{}, 4)

func askHyprland(request string) ([]byte, error) {
	signature, _, _ := hyprland()
	if signature == "" {
		return nil, Absent("Hyprland is not running")
	}
	// What the system says of a socket is of no help to anybody.
	silent := errors.New("Hyprland did not answer")
	until := time.Now().Add(askWithin)
	select {
	case asking <- struct{}{}:
		defer func() { <-asking }()
	case <-time.After(askWithin):
		return nil, silent
	}
	socket := filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "hypr", signature, ".socket.sock")
	conn, err := net.DialTimeout("unix", socket, askWithin)
	// Too many others wait. It doesn't take long.
	for errors.Is(err, syscall.EAGAIN) && time.Now().Before(until) {
		time.Sleep(5 * time.Millisecond)
		conn, err = net.DialTimeout("unix", socket, askWithin)
	}
	if err != nil {
		return nil, silent
	}
	defer conn.Close()
	_ = conn.SetDeadline(until)
	if _, err := conn.Write([]byte(request)); err != nil {
		return nil, silent
	}
	var out bytes.Buffer
	if _, err := out.ReadFrom(conn); err != nil {
		return nil, silent
	}
	return out.Bytes(), nil
}
