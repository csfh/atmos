package daemon

import (
	"fmt"
	"testing"
	"time"

	"github.com/godbus/dbus/v5"

	"github.com/csfh/atmos/backend/internal/bustest"
)

// desktop stands in for the portal of the desktop. It tells what it was asked for, and answers with what it is given.
type desktop struct {
	bus     *dbus.Conn
	asked   chan string
	answers chan []any
}

func (d *desktop) OpenFile(_, title string, options map[string]dbus.Variant) (dbus.ObjectPath, *dbus.Error) {
	return d.open("open", title, options)
}

func (d *desktop) SaveFile(_, title string, options map[string]dbus.Variant) (dbus.ObjectPath, *dbus.Error) {
	return d.open("save", title, options)
}

func (d *desktop) open(method, title string, options map[string]dbus.Variant) (dbus.ObjectPath, *dbus.Error) {
	folder, _ := options["current_folder"].Value().([]byte)
	name, _ := options["current_name"].Value().(string)
	d.asked <- fmt.Sprintf("%s %q %v %q %q %v", method, title, options["directory"].Value() == true, folder, name, options["filters"].Value())
	request := portalObject + "/request/one"
	go func() { _ = d.bus.Emit(request, portalRequest+".Response", <-d.answers...) }()
	return request, nil
}

// withDesktop has a session bus of the test's own, with a desktop on it if that is wanted.
func withDesktop(t *testing.T, there bool) *desktop {
	t.Helper()
	address, _ := bustest.Start(t)
	t.Setenv("DBUS_SESSION_BUS_ADDRESS", address)
	if !there {
		return nil
	}
	bus, err := dbus.Connect(address)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { bus.Close() })
	d := &desktop{bus, make(chan string, 1), make(chan []any, 1)}
	if err := bus.Export(d, portalObject, portalChooser); err != nil {
		t.Fatal(err)
	}
	if _, err := bus.RequestName(portal, dbus.NameFlagDoNotQueue); err != nil {
		t.Fatal(err)
	}
	return d
}

func chose(status uint32, files ...string) []any {
	return []any{status, map[string]dbus.Variant{"uris": dbus.MakeVariant(files)}}
}

// Files and folders are chosen in the dialog of the desktop, and only their path goes to the client.
func TestAFileIsChosenInTheDialogOfTheDesktop(t *testing.T) {
	desktop := withDesktop(t, true)
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	there := t.TempDir()
	for _, step := range []struct {
		value, asks string
		answer      []any
		path, code  string
	}{
		{
			`{"kind": "folder", "title": "Shots", "from": "` + there + `/gone/for good"}`, `open "Shots" true "` + there + `\x00" "" <nil>`,
			chose(0, "file:///data/my%20shots"), "/data/my shots", "",
		},
		{
			`{"kind": "open", "title": "Add", "endings": ["png", "md"]}`, `open "Add" false "" "" [[Files [[0 *.png] [0 *.PNG] [0 *.md] [0 *.MD]]]]`,
			chose(0, "file:///data/IMG%231.PNG", "file:///other"), "/data/IMG#1.PNG", "",
		},
		{`{"kind": "save", "title": "Save", "name": "a.md"}`, `save "Save" false "" "a.md" <nil>`, chose(1), "", "dismissed"},
		{`{"kind": "open", "title": "Add"}`, `open "Add" false "" "" <nil>`, chose(2), "", "unavailable"},
		{`{"kind": "open", "title": "Add", "endings": []}`, `open "Add" false "" "" <nil>`, chose(0, "sftp://host/a"), "", "failed"},
		{`{"kind": "open", "title": "Add"}`, `open "Add" false "" "" <nil>`, chose(0, "file:///data/%ff"), "", "failed"},
	} {
		desktop.answers <- step.answer
		got := c.reply(t, `{"id": 1, "op": "files.choose", "value": `+step.value+`}`)
		if asked := <-desktop.asked; asked != step.asks {
			t.Errorf("%s asks for %s, not %s", step.value, asked, step.asks)
		}
		result, _ := got["result"].(map[string]any)
		refused, _ := got["error"].(map[string]any)
		path, _ := result["path"].(string)
		code, _ := refused["code"].(string)
		if path != step.path || code != step.code {
			t.Errorf("%s: %v", step.value, got)
		}
	}
	for _, wrong := range []string{`{}`, `{"kind": "all"}`, `"open"`} {
		if got := c.reply(t, `{"id": 1, "op": "files.choose", "value": `+wrong+`}`); got["ok"] != false {
			t.Errorf("%s: %v", wrong, got)
		}
	}
}

// The desktop closes a dialog once whoever asked for it is off the bus.
func TestADialogGoesWithItsWindow(t *testing.T) {
	desktop := withDesktop(t, true)
	left := make(chan *dbus.Signal, 32)
	desktop.bus.Signal(left)
	if err := desktop.bus.AddMatchSignal(dbus.WithMatchMember("NameOwnerChanged")); err != nil {
		t.Fatal(err)
	}
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.ask(t, `{"id": 1, "op": "files.choose", "value": {"kind": "open", "title": "Add"}}`)
	<-desktop.asked
	// It goes on with all else meanwhile.
	if got := c.reply(t, `{"id": 2, "op": "version"}`); got["ok"] != true {
		t.Error(got)
	}
	c.Close()
	late := time.After(10 * time.Second)
	for {
		select {
		case change := <-left:
			if owner, _ := change.Body[len(change.Body)-1].(string); change.Name == "org.freedesktop.DBus.NameOwnerChanged" && owner == "" {
				return
			}
		case <-late:
			t.Fatal("it is still on the bus")
		}
	}
}

func TestADesktopMayHaveNoDialog(t *testing.T) {
	withDesktop(t, false)
	socket, _, _ := start(t, &Daemon{}, 0)
	got := dial(t, socket).reply(t, `{"id": 1, "op": "files.choose", "value": {"kind": "open", "title": "Add"}}`)
	if why, _ := got["error"].(map[string]any); why["code"] != "unavailable" {
		t.Error(got)
	}
	socket, _, _ = start(t, &Daemon{Root: t.TempDir()}, 0)
	got = dial(t, socket).reply(t, `{"id": 1, "op": "files.choose", "value": {"kind": "open", "title": "Add"}}`)
	if why, _ := got["error"].(map[string]any); why["code"] != "unavailable" {
		t.Error(got)
	}
}
