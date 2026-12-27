package daemon

import (
	"context"
	"errors"
	"net/url"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/godbus/dbus/v5"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// The desktop's own dialog for files and folders. It is another program that shows it, over the portal of the desktop.
const (
	portal        = "org.freedesktop.portal.Desktop"
	portalObject  = dbus.ObjectPath("/org/freedesktop/portal/desktop")
	portalChooser = "org.freedesktop.portal.FileChooser"
	portalRequest = "org.freedesktop.portal.Request"
	// opensWithin is how long the desktop has to open it. Whoever chooses has all the time.
	opensWithin = 30 * time.Second
)

// errNoDialog has the path typed instead.
var errNoDialog = metric.Absent("the desktop's dialog for files didn't open")

// globs are the files that a dialog offers, as the portal takes them. The kind of a pattern like *.png is 0.
type (
	globs struct {
		Name     string
		Patterns []glob
	}
	glob struct {
		Kind    uint32
		Pattern string
	}
)

// chooseFile has somebody choose a file or a folder, and answers with its path. It is dismissed if they don't, and
// closed if the client leaves.
func (s *session) chooseFile(ctx context.Context, req protocol.Request) {
	asked, _ := req.Value.(map[string]any)
	what := metric.Args(asked)
	method, options := "OpenFile", map[string]dbus.Variant{"handle_token": dbus.MakeVariant("atmos")}
	switch what.Text("kind") {
	case "open":
	case "save":
		method, options["current_name"] = "SaveFile", dbus.MakeVariant(what.Text("name"))
	case "folder":
		options["directory"] = dbus.MakeVariant(true)
	default:
		s.refuse(req, metric.Misasked(errors.New("files.choose takes a kind: open, save or folder")))
		return
	}
	if s.daemon.Root != "" {
		s.refuse(req, metric.Absent("a made-up machine has no desktop"))
		return
	}
	if from := what.Text("from"); from != "" {
		// Some dialogs show an error for a folder that isn't there.
		from = metric.NewHost(s.daemon.Root, time.Now()).Nearest(from)
		options["current_folder"] = dbus.MakeVariant(append([]byte(from), 0))
	}
	if endings, _ := what["endings"].([]any); len(endings) > 0 {
		options["filters"] = dbus.MakeVariant([]globs{{"Files", patterns(endings)}})
	}
	s.later(req, func() (any, error) {
		path, err := choose(ctx, method, what.Text("title"), options)
		return map[string]any{"path": path}, err
	})
}

// patterns are those of files with these endings. The dialog tells IMG_1.JPG from IMG_1.jpg.
func patterns(endings []any) []glob {
	var all []glob
	for _, ending := range endings {
		if ending, ok := ending.(string); ok {
			all = append(all, glob{0, "*." + ending}, glob{0, "*." + strings.ToUpper(ending)})
		}
	}
	return all
}

// choose opens the dialog, on a connection of its own: when that ends, the desktop closes it.
func choose(ctx context.Context, method, title string, options map[string]dbus.Variant) (string, error) {
	bus, err := dbus.ConnectSessionBus(dbus.WithContext(ctx))
	if err != nil {
		return "", errNoDialog
	}
	defer bus.Close()
	// It could be answered before the call is.
	said := make(chan *dbus.Signal, 8)
	bus.Signal(said)
	if err := bus.AddMatchSignalContext(ctx, dbus.WithMatchInterface(portalRequest), dbus.WithMatchMember("Response")); err != nil {
		return "", err
	}
	opening, stop := context.WithTimeout(ctx, opensWithin)
	defer stop()
	var request dbus.ObjectPath
	// No window is named that it belongs to: under Wayland, Atmos doesn't know its own.
	if err := bus.Object(portal, portalObject).CallWithContext(opening, portalChooser+"."+method, 0, "", title, options).Store(&request); err != nil {
		return "", errNoDialog
	}
	for signal := range said {
		if signal.Path == request && signal.Name == portalRequest+".Response" {
			return chosen(signal.Body)
		}
	}
	return "", errors.New("the desktop's dialog for files was lost")
}

// chosen is the path in the answer of the desktop.
func chosen(answer []any) (string, error) {
	var status uint32
	var results map[string]dbus.Variant
	if err := dbus.Store(answer, &status, &results); err != nil {
		return "", err
	}
	switch status {
	case 0:
	case 1:
		return "", metric.ErrDismissed
	default:
		return "", errNoDialog
	}
	files, _ := results["uris"].Value().([]string)
	if len(files) == 0 {
		return "", metric.ErrDismissed
	}
	file, err := url.Parse(files[0])
	switch {
	case err != nil:
		return "", err
	case file.Scheme != "file" || file.Host != "" && file.Host != "localhost":
		return "", errors.New("choose a file on this machine")
	case !utf8.ValidString(file.Path):
		return "", errors.New("the name of that file can't be read")
	}
	return file.Path, nil
}
