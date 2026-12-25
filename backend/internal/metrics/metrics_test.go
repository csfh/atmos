package metrics

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"maps"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rustgen"
)

var update = flag.Bool("update", false, "write what the metrics give to expected.json, to be looked through")

// machine is a made-up laptop with the files of rounds laid over each other.
func machine(t *testing.T, rounds ...string) string {
	root := t.TempDir()
	for _, round := range rounds {
		if out, err := exec.Command("cp", "-a", "testdata/"+round+"/.", root).CombinedOutput(); err != nil {
			t.Fatalf("%v: %s", err, out)
		}
	}
	return root
}

type expectation struct {
	Reason  string          `json:"reason,omitempty"`
	Values  metric.Values   `json:"values,omitempty"`
	Rows    []metric.Row    `json:"rows,omitempty"`
	Options []metric.Option `json:"options,omitempty"`
}

// Every metric is read from testdata/before, then a second later with testdata/after on top, and
// must give what expected.json says.
func TestEveryMetricReadsItsFixture(t *testing.T) {
	data, err := os.ReadFile("testdata/expected.json")
	if err != nil {
		t.Fatal(err)
	}
	var expected map[string]expectation
	if err := json.Unmarshal(data, &expected); err != nil {
		t.Fatal(err)
	}
	now := time.UnixMilli(1_800_000_000_000)
	before, after := metric.NewHost(machine(t, "before"), now), metric.NewHost(machine(t, "before", "after"), now.Add(time.Second))
	for _, h := range []*metric.Host{before, after} {
		h.SetCollecting(func() (bool, error) { return true, nil })
	}
	got := map[string]expectation{}
	for _, m := range metric.All() {
		r, err := m.Replay(before, after)
		if err != nil && r.State != metric.Unavailable {
			t.Errorf("%s: %v", m.Name, err)
		}
		// Through JSON, so that both sides have the same types.
		text, _ := json.Marshal(expectation{r.Reason, r.Values, r.Rows, r.Options})
		var e expectation
		_ = json.Unmarshal(text, &e)
		got[m.Name] = e
		want, ok := expected[m.Name]
		switch {
		case *update:
		case !ok:
			t.Errorf("%s has no fixture: add its files to testdata and run the test with -update", m.Name)
		case !reflect.DeepEqual(e, want):
			t.Errorf("%s: got %+v, want %+v", m.Name, e, want)
		}
		delete(expected, m.Name)
	}
	if *update {
		names := slices.Sorted(maps.Keys(got))
		out := []byte("{\n")
		for i, name := range names {
			value, _ := json.Marshal(got[name])
			out = fmt.Appendf(out, "  %q: %s", name, value)
			if i < len(names)-1 {
				out = append(out, ',')
			}
			out = append(out, '\n')
		}
		if err := os.WriteFile("testdata/expected.json", append(out, "}\n"...), 0o644); err != nil {
			t.Fatal(err)
		}
		return
	}
	for name := range expected {
		t.Errorf("expected.json has %s, which is not registered", name)
	}
}

func TestTheRustSideIsUpToDate(t *testing.T) {
	got, err := os.ReadFile("../../" + rustgen.Path)
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != rustgen.Source(metric.All(), metric.Actions()) {
		t.Error("crates/metrics/src/generated.rs is out of date: run `just build`")
	}
}

func TestAMalformedStatIsAnError(t *testing.T) {
	for _, stat := range []string{"", "intr 1\n", "cpu 1 2 3\n", "cpu 1 2 3 4 5 6 7 x\n"} {
		dir := t.TempDir()
		if err := os.MkdirAll(dir+"/proc", 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(dir+"/proc/stat", []byte(stat), 0o600); err != nil {
			t.Fatal(err)
		}
		if got, err := cpuTimes(metric.NewHost(dir, time.Now())); err == nil {
			t.Errorf("%q gave %v", stat, got)
		}
	}
}

func TestAMachineWithoutBluetoothSaysSo(t *testing.T) {
	dir := t.TempDir()
	if err := os.MkdirAll(dir+"/dbus", 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(dir+"/dbus/org.bluez.json", []byte(`{"/org/bluez": {}}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, m := range metric.All() {
		if m.Name == "bluetooth.powered" {
			if r, _ := m.Replay(metric.NewHost(dir, time.Now())); r.State != metric.Unavailable || r.Reason != "no Bluetooth adapter" {
				t.Errorf("got %+v", r)
			}
		}
	}
}

// A device that a scan has found can still be paired for a while after it.
func TestPairable(t *testing.T) {
	type device = map[string]any
	objects := metric.Objects{"/org/bluez/hci0": {"org.bluez.Adapter1": {"Powered": true}}}
	for name, about := range map[string]device{
		"Heard":             {"RSSI": int16(-60)},
		"Heard a while ago": {},
		"Failed to pair":    {"Trusted": true},
		"Failed, and back":  {"Trusted": true, "RSSI": int16(-40)},
		"Paired":            {"Paired": true, "RSSI": int16(-50)},
		"":                  {"RSSI": int16(-70)},
	} {
		about["Address"], about["Name"] = "of "+name, name
		objects["/org/bluez/hci0/dev_"+name] = map[string]map[string]any{"org.bluez.Device1": about}
	}
	var got []string
	for _, row := range pairable(objects) {
		got = append(got, row["name"].(string))
	}
	if want := []string{"Failed, and back", "Heard", "Heard a while ago"}; !slices.Equal(got, want) {
		t.Errorf("%q, not %q", got, want)
	}
}

// The switch of an agent is about the account that it is used with.
func TestBluetoothKind(t *testing.T) {
	for icon, want := range map[any]string{"audio-headset": "Headset", "unknown": "", nil: "", "network-wireless": ""} {
		if got := bluetoothKind(map[string]any{"Icon": icon}); got != want {
			t.Errorf("%v is %q, not %q", icon, got, want)
		}
	}
}

func TestAgentAccounts(t *testing.T) {
	connected := func(files map[string]string) map[any]any {
		root := machine(t, "before")
		for path, text := range files {
			if err := os.MkdirAll(filepath.Dir(root+path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(root+path, []byte(text), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		rows, err := agentList(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		on := map[any]any{}
		for _, row := range rows {
			on[row["id"]] = row["connected"]
		}
		return on
	}
	const asks = "omarchy-agent-account-home"
	atmos := `{"mcpServers": {"atmos": {}}}`
	for name, c := range map[string]struct {
		files        map[string]string
		claude, grok bool
	}{
		"one account": {nil, true, true},
		"the first of them": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "", "/commands/" + asks + " grok": "\n",
		}, true, true},
		"others, not connected": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "/data/work\n", "/commands/" + asks + " grok": "/data/work\n",
		}, false, false},
		"another, connected": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "/data/work\n", "/data/work/.claude.json": atmos,
		}, true, true},
		"a folder of one's own": {map[string]string{"/environment": "HOME=/home/user CLAUDE_CONFIG_DIR=/data/own"}, false, true},
	} {
		on := connected(c.files)
		if on["claude"] != c.claude || on["grok"] != c.grok {
			t.Errorf("%s: %v", name, on)
		}
	}
}

func TestDisplayTitle(t *testing.T) {
	for want, m := range map[string]monitor{
		"ASUSTek PA32QCV":           {Name: "DP-1", Make: "ASUSTek COMPUTER INC", Model: "PA32QCV"},
		"Dell U2723QE":              {Name: "DP-2", Make: "Dell Inc.", Model: "U2723QE"},
		"Samsung Odyssey G9":        {Name: "DP-3", Make: "Samsung Electric Company", Model: "Odyssey G9"},
		"Shenzhen Some VX1":         {Name: "DP-4", Make: "Shenzhen Some Co., Ltd.", Model: "VX1"},
		"Electronics X":             {Name: "DP-5", Make: "Electronics", Model: "X"},
		"Built-in display":          {Name: "eDP-1", Make: "BOE", Model: "0x0BCA"},
		"What it says about itself": {Name: "HDMI-A-1", Description: "What it says about itself"},
	} {
		if got := m.title(); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestDispatched(t *testing.T) {
	for want, b := range map[string][2]string{
		"":                         {"__lua", ""},
		"Runs a command":           {"HL.Dispatcher(exec_cmd)", "476"},
		"Runs foot -e top":         {"exec", "foot -e top"},
		"Close the window":         {"killactive", ""},
		"Movefocus l":              {"movefocus", "l"},
		"Workspace toggle special": {"HL.Dispatcher(workspace.toggle_special)", "12"},
	} {
		if got := dispatched(b[0], b[1]); got != want {
			t.Errorf("%v: %q, not %q", b, got, want)
		}
	}
}

func TestSlotName(t *testing.T) {
	for name, want := range map[string]string{
		"P0 CHANNEL A DIMM 0": "Channel A, DIMM 0",
		"P1 CHANNEL A DIMM 0": "Processor 1, channel A, DIMM 0",
		"ChannelA-DIMM0":      "ChannelA-DIMM0",
	} {
		if got := slotName(name); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestFlatpakSize(t *testing.T) {
	for text, want := range map[string]float64{"474.7\u00a0MB": 474.7e6, "1.2 GB": 1.2e9, "12 kB": 12e3, "": 0, "?": 0, "3 things": 0} {
		if got := flatpakSize(text); got != want {
			t.Errorf("%q: %v, not %v", text, got, want)
		}
	}
}

func TestWholeDevices(t *testing.T) {
	rows := wholeDevices(map[string][]string{
		"Mouse": {
			"drop-inc.-ctrl-v2-mouse", "drop-inc.-ctrl-v2-consumer-control-1", "razer-razer-viper-1", "razer-razer-viper-mouse",
			"razer-razer-viper-keyboard-1", "logitech-mx-master-3", "usb-optical-mouse", "some-touchpad", "ydotoold-virtual-device-1",
		},
		"Keyboard": {
			"power-button", "video-bus", "logitech-brio-consumer-control", "hl-virtual-keyboard-fcitx5", "ydotoold-virtual-device",
			"drop-inc.-ctrl-v2", "drop-inc.-ctrl-v2-keyboard", "drop-inc.-ctrl-v2-system-control", "drop-inc.-ctrl-v2-consumer-control",
			"razer-razer-viper", "razer-razer-viper-keyboard", "at-translated-set-2-keyboard", "",
		},
		"Tablet": {"wacom-one"},
	}, nil)
	var got []string
	for _, r := range rows {
		got = append(got, fmt.Sprint(r["kind"], ": ", r["name"]))
	}
	want := []string{
		"Keyboard: At Translated Set 2 Keyboard", "Keyboard: Drop Ctrl V2",
		"Mouse: Logitech Mx Master 3", "Mouse: Razer Viper", "Mouse: Usb Optical Mouse", "Tablet: Wacom One", "Touchpad: Some Touchpad",
	}
	if !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

func TestProgramName(t *testing.T) {
	root := t.TempDir()
	for pid, line := range map[string]string{
		"1": "/usr/lib/xdg-desktop-portal-hyprland\x00",
		"2": "/bin/bash\x00/usr/bin/omarchy-launch-screensaver\x00force\x00",
		"3": "/opt/some where/superwhisper-indicator --type=renderer --dir=/a/b",
		"4": "/usr/lib/firefox/firefox\x00-contentproc\x00",
		"5": "",
		"7": "/proc/self/exe\x00worker\x00",
		"8": "node\x00/usr/bin/some-server\x00",
	} {
		file := filepath.Join(root, "proc", pid, "cmdline")
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(line), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for pid, program := range map[string]string{"7": "/opt/talk/talk (deleted)", "8": "/usr/bin/node"} {
		if err := os.Symlink(program, filepath.Join(root, "proc", pid, "exe")); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for _, c := range [][3]string{
		{"7", "exe", "talk"},
		{"8", "node-MainThread", "node"},
		{"8", "MainThread", "node"},
		{"5", "MainThread", "MainThread"}, // somebody else's, whose file can't be seen
		{"1", "xdg-desktop-por", "xdg-desktop-portal-hyprland"},
		{"2", "omarchy-launch-", "omarchy-launch-screensaver"},
		{"3", "superwhisper-in", "superwhisper-indicator"},
		{"4", "Isolated Web Co", "Isolated Web Co"},
		{"5", "kworker/u64:3-e", "kworker/u64:3-e"},
		{"6", "xdg-desktop-por", "xdg-desktop-por"},
		{"1", "xdg-desktop", "xdg-desktop"},
	} {
		if got := programName(h, c[0], c[1]); got != c[2] {
			t.Errorf("%q is called %q, not %q", c[1], got, c[2])
		}
	}
}

func TestChargeLimit(t *testing.T) {
	for there, want := range map[string]string{"true": "this machine can't limit charging", "false": "no battery"} {
		root := t.TempDir()
		for name, text := range map[string]string{
			"commands/omarchy-battery-limit status": "unsupported\n",
			"dbus/org.freedesktop.UPower.json": `{"/org/freedesktop/UPower/devices/DisplayDevice": {
				"org.freedesktop.UPower.Device": {"IsPresent": ` + there + `, "Percentage": 81}}}`,
		} {
			file := filepath.Join(root, name)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if _, err := metric.NewHost(root, time.Now()).Value("battery.charge_limit"); err == nil || err.Error() != want {
			t.Errorf("with a battery %s: %v", there, err)
		}
	}
}

func TestTouchpads(t *testing.T) {
	device := func(name, properties, keys string) string {
		return "N: Name=\"" + name + "\"\nB: PROP=" + properties + "\nB: KEY=" + keys + "\n\n"
	}
	got := touchpads(device("bcm5974", "5", "e520 10000 0 0 0 0") + // An Apple one.
		device("Some Mouse", "0", "ff0000 0 0 0 0") +
		device("Screen", "2", "e520 10000 0 0 0 0") +
		device("Everything", "0", "ffff ffff ffff ffff ffff ffff") +
		device("Buttons", "0", "4000"))
	if !slices.Equal(got, []string{"bcm5974"}) {
		t.Errorf("%q", got)
	}
	rows := wholeDevices(map[string][]string{"Mouse": {"bcm5974", "some-mouse"}}, got)
	if len(rows) != 2 || rows[1]["kind"] != "Touchpad" || rows[1]["id"] != "bcm5974" {
		t.Error(rows)
	}
}

// Without a microphone wpctl has no answer and doesn't fail, and without speakers PipeWire plays on something
// that isn't there. All settings of one say the same, so that the window can tell it once.
func TestNoSoundDevices(t *testing.T) {
	root := t.TempDir()
	if err := os.Mkdir(filepath.Join(root, "commands"), 0o755); err != nil {
		t.Fatal(err)
	}
	for command, answer := range map[string]string{
		"wpctl get-volume @DEFAULT_AUDIO_SOURCE@": "\n",
		"wpctl get-volume @DEFAULT_AUDIO_SINK@":   "Volume: 1.00\n",
		"pactl get-default-sink":                  "auto_null\n",
		"pactl get-default-source":                "@DEFAULT_SOURCE@\n",
		"pactl -f json list sinks":                `[{"index": 33, "name": "auto_null", "description": "Dummy Output"}]`,
		"pactl -f json list sources":              `[{"index": 33, "name": "auto_null.monitor", "description": "Monitor of Dummy Output"}]`,
	} {
		if err := os.WriteFile(filepath.Join(root, "commands", command), []byte(answer), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for name, want := range map[string]string{
		"audio.volume": "no speakers or headphones", "audio.muted": "no speakers or headphones",
		"audio.microphone_volume": "no microphone", "audio.microphone_muted": "no microphone",
	} {
		if _, err := h.Value(name); err == nil || err.Error() != want {
			t.Errorf("%s: %v, not %s", name, err, want)
		}
	}
	for device, choice := range map[string]metric.Choice{
		speaker: audioDevice("a", speaker, "sinks", "sink", "x"), microphone: audioDevice("b", microphone, "sources", "source", "x"),
	} {
		if options, err := choice.Find(h); err != noSound[device] {
			t.Errorf("%s: %v, %v", device, options, err)
		}
	}
}

// The recorder's file says when it began, and is left behind by one that crashed.
func TestRecordingTime(t *testing.T) {
	t.Setenv("XDG_RUNTIME_DIR", "/run/user/7")
	root, now := t.TempDir(), time.Now()
	file := filepath.Join(root, "run/user/7/omarchy-screenrecord-pid")
	for _, dir := range []string{filepath.Dir(file), filepath.Join(root, "proc/41")} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	for _, c := range []struct {
		pid   string
		began time.Duration
		want  float64 // less than none if there is none
	}{{"", 0, -1}, {"41\n", 90 * time.Second, 90}, {"41\n", -time.Minute, 0}, {"42\n", time.Minute, -1}, {"\n", time.Minute, -1}} {
		if c.pid != "" {
			if err := os.WriteFile(file, []byte(c.pid), 0o600); err != nil {
				t.Fatal(err)
			}
			if err := os.Chtimes(file, now, now.Add(-c.began)); err != nil {
				t.Fatal(err)
			}
		}
		got, err := recordingTime(metric.NewHost(root, now))
		if c.want < 0 && (err == nil || err.Error() != "not recording") || c.want >= 0 && (err != nil || math.Abs(got-c.want) > 0.01) {
			t.Errorf("%q since %v: %v, %v", c.pid, c.began, got, err)
		}
	}
}

func TestAudioOptions(t *testing.T) {
	node := func(about, sent, nick, card string) audioNode {
		return audioNode{Name: about, Description: about, Properties: map[string]string{
			"device.profile.description": sent, "node.nick": nick, "device.nick": card,
		}}
	}
	var got []string
	for _, o := range audioOptions([]audioNode{
		node("Navi 21/23 HDMI/DP Audio Controller Digital Stereo (HDMI 5) [PA32QCV]", "Digital Stereo (HDMI 5)", "PA32QCV", "HDA ATI HDMI"),
		node("Navi 21/23 HDMI/DP Audio Controller Digital Stereo (HDMI 2)", "Digital Stereo (HDMI 2)", "HDA ATI HDMI", "HDA ATI HDMI"),
		node("Seiren V3 Analog Stereo", "Analog Stereo", "Seiren V3", "Seiren V3"),
		node("Card Analog Stereo", "Analog Stereo", "Card", "Card"),
		node("Card Digital Stereo (IEC958)", "Digital Stereo (IEC958)", "Card", "Card"),
		{Description: "Headset"},
	}) {
		got = append(got, o.Label)
	}
	want := []string{
		"PA32QCV (display)", "Navi 21/23 HDMI/DP Audio Controller", "Seiren V3",
		"Card Analog Stereo", "Card Digital Stereo (IEC958)", "Headset",
	}
	if !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

// aProcess is one of a made-up machine, with 100 pages in memory of which it shares 60.
type aProcess struct {
	pid, name, parent, job, exe, line, began string
	busy                                     int
}

func (p aProcess) write(t *testing.T, root string) {
	t.Helper()
	dir := filepath.Join(root, "proc", p.pid)
	if err := os.RemoveAll(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for name, text := range map[string]string{
		"stat":    fmt.Sprintf("%s (%s) S %s %s 1 0 -1 0 0 0 0 0 %d 1 0 0 20 0 1 0 %s 0 100 0", p.pid, p.name, p.parent, p.job, p.busy, p.began),
		"statm":   "900 100 60 0 0 0 0",
		"cmdline": p.line + "\x00\x00",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if p.exe != "" {
		if err := os.Symlink(p.exe, filepath.Join(dir, "exe")); err != nil {
			t.Fatal(err)
		}
	}
}

func TestAtmosdDoesNotEndItself(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for _, action := range []string{"system.end_process", "system.kill_process"} {
		_, err := h.Act(action, map[string]any{"pid": strconv.Itoa(os.Getpid())})
		if err == nil || !strings.Contains(err.Error(), "Atmos needs this program") {
			t.Errorf("%s: %v", action, err)
		}
	}
	if did := strings.Join(h.Did(), ""); did != "" {
		t.Errorf("it ran %q", did)
	}
}

// What checkupdates says is told in plain words, where that is known.
func TestWhyUpdatesAreNotKnown(t *testing.T) {
	const offline = "the package servers did not answer. Check the internet connection"
	for said, want := range map[string]string{
		"sh: ==> ERROR: Cannot fetch updates":            offline,
		"sh did not answer":                              offline,
		"sh: ==> ERROR: Cannot find the fakeroot binary": "sh: ==> ERROR: Cannot find the fakeroot binary",
	} {
		if got := notLooked(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q, not %q", said, got, want)
		}
	}
}

// What kill says is told in plain words.
func TestWhyAProgramWasNotEnded(t *testing.T) {
	for said, want := range map[string]string{
		"kill: sending signal to 77 failed: No such process":         "this program has already ended",
		"kill: sending signal to 77 failed: Operation not permitted": "this program belongs to another user",
		"kill: is not installed":                                     "kill: is not installed",
	} {
		if got := notEnded(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q, not %q", said, got, want)
		}
	}
	if notEnded(nil) != nil {
		t.Error("a program that was ended has a problem")
	}
}

// A browser is one program, a shell and what it runs are two.
func TestPrograms(t *testing.T) {
	root, began := t.TempDir(), time.Now()
	all := []aProcess{
		{pid: "10", name: "browser", parent: "1", job: "10", exe: "/browser", busy: 3},
		{pid: "11", name: "browser", parent: "10", job: "10", exe: "/browser", busy: 6},
		{pid: "12", name: "Web (a) Content", parent: "11", job: "10", exe: "/browser", busy: 120}, // by what it runs
		{pid: "13", name: "cat", parent: "10", job: "10", exe: "/cat"},
		{pid: "20", name: "bash", parent: "1", job: "20", exe: "/bash", busy: 15},
		{pid: "21", name: "bash", parent: "20", job: "21", exe: "/bash", busy: 18}, // a script, which is a job of its own
		{pid: "30", name: "kworker/1", parent: "2", job: "0"},
		{pid: "31", name: "kworker/1", parent: "30", job: "0"},
		{pid: "40", name: "server", parent: "1", job: "40"}, // somebody else's
		{pid: "41", name: "helper", parent: "40", job: "40"},
		{pid: "50", name: "new", parent: "1", job: "50", busy: 29}, // The number was another's, that did more.
	}
	for _, p := range all {
		p.began, p.busy = "5", 7000
		p.write(t, root)
	}
	var w workload
	h := metric.NewHost(root, began)
	rows, err := w.programs(h)
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range rows {
		if row["cpu"] != 0.0 {
			t.Errorf("%v uses %v before anything is known of it", row["name"], row["cpu"])
		}
	}
	page := float64(os.Getpagesize())
	alone := func(cpu float64) [3]any { return [3]any{cpu, 100 * page, 1.0} }
	want := map[any][3]any{
		"10": {43.0, 180 * page, 3.0}, "13": alone(0), "20": alone(5), "21": alone(6), "30": alone(0), "31": alone(0),
		"40": alone(0), "41": alone(0), "50": alone(10),
	}
	for _, p := range all {
		p.began, p.busy = "5", p.busy+7000
		if p.pid == "50" {
			p.began, p.busy = "6", p.busy-7000
		}
		p.write(t, root)
	}
	h = metric.NewHost(root, began.Add(3*time.Second))
	if rows, err = w.programs(h); err != nil {
		t.Fatal(err)
	}
	got := map[any][3]any{}
	for _, row := range rows {
		got[row["pid"]] = [3]any{row["cpu"], row["memory"], row["parts"]}
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
	if first := rows[0]["pid"]; first != "10" {
		t.Errorf("%v is first, but the browser is the busiest", first)
	}
	// What was a while ago says nothing about now.
	if rows, err = w.programs(metric.NewHost(root, began.Add(time.Minute))); err != nil || rows[0]["cpu"] != 0.0 {
		t.Errorf("%v, %v", rows[0], err)
	}
	for first, want := range map[string][]string{"10": {"11", "12"}, "11": {"12"}, "12": nil, "20": nil, "50": nil, "99": nil} {
		if got := partsOf(h, first); !slices.Equal(got, want) {
			t.Errorf("the parts of %s are %v, not %v", first, got, want)
		}
	}
	if rows, err := w.programs(metric.NewHost(t.TempDir(), began)); err == nil {
		t.Errorf("a machine without processes has %v", rows)
	}
}

// The first look at a real machine is two, as one says nothing about how busy it is.
func TestProgramsOfThisMachine(t *testing.T) {
	stop := make(chan struct{})
	go func() {
		for {
			select {
			case <-stop:
				return
			default:
			}
		}
	}()
	defer close(stop)
	rows, err := new(workload).programs(metric.NewHost("", time.Now()))
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range rows {
		if row["pid"] == strconv.Itoa(os.Getpid()) {
			if row["cpu"].(float64) < 5 || row["memory"].(float64) < 1<<20 {
				t.Errorf("this test, which is busy: %v", row)
			}
			return
		}
	}
	t.Error("this test isn't among them")
}

// The hundreds of processes of the kernel are one row. In a container the number of the first is another's.
func TestTheKernelIsOneProgram(t *testing.T) {
	for first, want := range map[string]map[any]any{
		"kthreadd": {"Linux kernel": 3.0, "bash": 1.0},
		"nginx":    {"nginx": 1.0, "kworker/0:1": 1.0, "ksoftirqd/0": 1.0, "bash": 1.0},
	} {
		root := t.TempDir()
		for _, p := range []aProcess{
			{pid: "2", name: first, parent: "0", job: "0"},
			{pid: "30", name: "kworker/0:1", parent: "2", job: "0"},
			{pid: "31", name: "ksoftirqd/0", parent: "2", job: "0"},
			{pid: "40", name: "bash", parent: "1", job: "40"},
		} {
			p.began = "5"
			p.write(t, root)
		}
		rows, err := new(workload).programs(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		got := map[any]any{}
		for _, row := range rows {
			got[row["name"]] = row["parts"]
		}
		if !maps.Equal(got, want) {
			t.Errorf("%s: %v, not %v", first, got, want)
		}
	}
}

// ss is only asked again when a socket that waits for others comes or goes, and not for each connection.
func TestWaitingSockets(t *testing.T) {
	root := t.TempDir()
	const head = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n"
	socket := func(address, state, inode string) string {
		return "   0: " + address + " 00000000:0000 " + state + " 00000000:00000000 00:00000000 00000000  1000        0 " + inode + " 1 0 100 0 0 10 0\n"
	}
	sign := func(tcp, udp string) string {
		t.Helper()
		dir := filepath.Join(root, "proc/net")
		if err := errors.Join(os.MkdirAll(dir, 0o755), os.WriteFile(dir+"/tcp", []byte(head+tcp), 0o644), os.WriteFile(dir+"/udp", []byte(head+udp), 0o644)); err != nil {
			t.Fatal(err)
		}
		return waiting(metric.NewHost(root, time.Now()))
	}
	web, dns := socket("0100007F:1F90", "0A", "11"), socket("00000000:0035", "07", "12")
	first := sign(web, dns)
	if first == "" {
		t.Fatal("two wait")
	}
	if got := sign(web+socket("0100007F:1F90", "01", "13"), dns+socket("0100007F:9999", "01", "14")); got != first {
		t.Errorf("a connection is no socket that waits: %q, not %q", got, first)
	}
	for what, got := range map[string]string{
		"another TCP port": sign(web+socket("00000000:0016", "0A", "15"), dns), "another UDP port": sign(web, dns+socket("00000000:14E9", "07", "16")),
		"one that is gone": sign("", dns), "another program at the same port": sign(socket("0100007F:1F90", "0A", "17"), dns),
	} {
		if got == first {
			t.Errorf("%s goes unnoticed", what)
		}
	}
}

// Wine starts all processes of a Windows program alike. Only those that say so are parts of another.
func TestWindowsPrograms(t *testing.T) {
	root := t.TempDir()
	const shop, game = `C:\Shop\Shop.exe`, `C:\Shop\Game.exe`
	for _, p := range []aProcess{
		{pid: "9", name: "pv-adverb", parent: "1", exe: "/pv-adverb", line: "pv-adverb"},
		{pid: "10", name: "CrBrowserMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--from-launcher"},
		{pid: "11", name: "CrGpuMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"},
		{pid: "12", name: "CrRendererMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--log\x00--type=renderer"},
		{pid: "13", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game + "\x00-login"},
		{pid: "14", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game}, // opened twice
		{pid: "15", name: "CrGpuMain", parent: "9", exe: "/wine64-preloader", line: game + "\x00--type=gpu-process"},
		{pid: "16", name: "CrGpuMain", parent: "8", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"}, // of another Wine
		{pid: "17", name: "odd", parent: "9", exe: "/odd", line: shop + "\x00--type=gpu-process"},                  // not of Wine
	} {
		p.job, p.began = p.pid, "5"
		p.write(t, root)
	}
	h := metric.NewHost(root, time.Now())
	rows, err := new(workload).programs(h)
	if err != nil {
		t.Fatal(err)
	}
	got := map[any]string{}
	for _, row := range rows {
		got[row["pid"]] = fmt.Sprint(row["name"], " ", row["parts"])
	}
	want := map[any]string{
		"9": "pv-adverb 1", "10": "Shop.exe 3", "13": "Game.exe 1", "14": "Game.exe 1", "15": "Game.exe 1", "16": "Shop.exe 1", "17": "odd 1",
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
	for first, want := range map[string][]string{"10": {"11", "12"}, "11": nil, "13": nil, "9": nil} {
		if got := partsOf(h, first); !slices.Equal(got, want) {
			t.Errorf("the parts of %s are %v, not %v", first, got, want)
		}
	}
}

// A Windows program has the icon of the app that was opened to start it, and no other program has.
func TestAWindowsProgramHasTheIconOfItsLauncher(t *testing.T) {
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	launcher := h.Home(".local/share/applications/game.desktop")
	put := func(file, text string) {
		t.Helper()
		if err := os.WriteFile(filepath.Join(root, file), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	put(launcher, "[Desktop Entry]\nType=Application\nName=The Game\nIcon=atmos-test-browser\nExec=play-it\n")
	put(h.Home("game.desktop"), "[Desktop Entry]\nIcon=atmos-test-browser\n")
	const line, opened = `C:\Game.exe`, "GIO_LAUNCHED_DESKTOP_FILE="
	for what, c := range map[string]struct {
		exe, environment string
		has              bool
	}{
		"one opened from its launcher":       {"/wine64-preloader", "SECRET=1\x00" + opened + launcher + "\x00HOME=/", true},
		"what Wine runs beside it":           {"/usr/bin/wineserver", opened + launcher, true},
		"one started in a terminal":          {"/wine64-preloader", "SECRET=1\x00HOME=/", false},
		"a file that isn't in the menu":      {"/wine64-preloader", opened + h.Home("game.desktop"), false},
		"a launcher that is gone":            {"/wine64-preloader", opened + h.Home(".local/share/applications/gone.desktop"), false},
		"what isn't a launcher":              {"/wine64-preloader", opened + "/etc/passwd", false},
		"another program from that launcher": {"/usr/bin/play-it-now", opened + launcher, false},
	} {
		aProcess{pid: "4242", name: "Game.exe", parent: "1", job: "4242", began: "5", exe: c.exe, line: line}.write(t, root)
		put("proc/4242/environ", c.environment)
		h := metric.NewHost(root, time.Now())
		rows, err := new(workload).programs(h)
		at := slices.IndexFunc(rows, func(r metric.Row) bool { return r["pid"] == "4242" })
		if err != nil || at < 0 {
			t.Fatalf("%s: %v, %v", what, rows, err)
		}
		if icon := rows[at]["icon"]; (icon != "") != c.has {
			t.Errorf("%s: %q", what, icon)
		}
	}
	if icon := launcherIcon(h, "../proc/4242"); icon != "" {
		t.Errorf("no process: %q", icon)
	}
}

// What to run elsewhere is told only while it works, and with the port, if that isn't the usual one.
func TestTheCommandToSignInFromElsewhere(t *testing.T) {
	root := machine(t, "before")
	commands := filepath.Join(root, "commands")
	change := func(file, old, now string) {
		t.Helper()
		path := filepath.Join(commands, file)
		text, err := os.ReadFile(path)
		if err != nil || !strings.Contains(string(text), old) {
			t.Fatalf("%s has no %q: %v", file, old, err)
		}
		if err := os.WriteFile(path, []byte(strings.ReplaceAll(string(text), old, now)), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	is := func(want string) {
		t.Helper()
		got, err := sshCommand(metric.NewHost(root, time.Now()))
		if err != nil {
			got = err.Error()
		}
		if got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
	is("ssh user@192.0.2.7")
	change("ss -H -tulnp --cgroup", ":22 ", ":2222 ")
	is("ssh -p 2222 user@192.0.2.7")
	unit := "systemctl show sshd.service -p LoadState,ActiveState,UnitFileState"
	change(unit, "ActiveState=active", "ActiveState=inactive")
	is("SSH server is off")
	change(unit, "LoadState=loaded", "LoadState=not-found")
	is("OpenSSH is not installed")
}

// Omarchy removes the launchers of terminal apps. Others that only have to do with a terminal are left alone.
func TestALauncherOfATerminalAppIsKnown(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	mine := h.Home(".local/share/applications")
	for exec, want := range map[string]string{
		"xdg-terminal-exec --app-id=TUI.tile -e btop":   appOfTerminal,
		"xdg-terminal-exec -e btop --all":               appOfTerminal,
		"$TERMINAL --class=TUI.float -e dua i":          appOfTerminal,
		"xdg-terminal-exec":                             appOfLauncher,
		"xdg-terminal-exec my-editor":                   appOfLauncher,
		"xdg-terminal-exec --title=a-e my-editor":       appOfLauncher,
		"omarchy-launch-terminal":                       appOfLauncher,
		"omarchy-launch-webapp https://example.com -e ": appOfWeb,
	} {
		if got := (entry{"Exec": exec}).uninstalls(h, mine, "x"); got != want {
			t.Errorf("%s: %q, not %q", exec, got, want)
		}
	}
	if got := (entry{"Exec": "xdg-terminal-exec -e btop"}).uninstalls(h, "/var/lib/flatpak/exports/share/applications", "x"); got != "" {
		t.Errorf("one that isn't the user's: %q", got)
	}
}

// Flatpak has apps for one user, too, and is told which of them to uninstall and where from.
func TestAFlatpakAppIsUninstalledFromWhereItIs(t *testing.T) {
	root := machine(t, "before")
	write := func(file, text string) {
		t.Helper()
		file = filepath.Join(root, file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	const own, mine = "home/user/.local/share/flatpak/exports/share/applications/", "home/user/.local/share/applications/"
	launcher := func(of string) string {
		return "[Desktop Entry]\nType=Application\nName=Game\nExec=flatpak run x\nX-Flatpak=" + of + "\n"
	}
	write(own+"org.x.Game.desktop", launcher("org.x.Game"))
	write(own+"org.x.Game.editor.desktop", launcher("org.x.Game"))
	write(own+"org.x.Trick.desktop", launcher("org.x.Trick; reboot"))
	// The user has their own launcher of this one, and nothing of Flatpak's is in it.
	write(own+"org.x.Stream.desktop", launcher("org.x.Stream"))
	write(mine+"org.x.Stream.desktop", "[Desktop Entry]\nType=Application\nName=Stream\nExec=\"/home/user/my stream\"\n")

	h := metric.NewHost(root, time.Now())
	for id, want := range map[string]string{
		"org.x.Game": "--user org.x.Game", "org.x.Game.editor": "--user org.x.Game", "org.x.Stream": "--user org.x.Stream",
		"org.x.Paint": "--system org.x.Paint", "org.x.Trick": "",
	} {
		_, err := uninstall(h, metric.Args{"id": id})
		all := h.Did()
		did := all[len(all)-1]
		if want == "" {
			if err == nil || slices.ContainsFunc(all, func(line string) bool { return strings.Contains(line, "Trick") }) {
				t.Errorf("%s: %v %s", id, err, did)
			}
		} else if err != nil || !strings.HasSuffix(did, "flatpak uninstall "+want) {
			t.Errorf("%s: %v %s", id, err, did)
		}
	}
}

// A web app that is gone isn't opened by the next login either.
func TestAnUninstalledWebAppDoesNotStartAtLogin(t *testing.T) {
	root := machine(t, "before")
	do := func(run func(*metric.Host, metric.Args) (string, error), args metric.Args) {
		t.Helper()
		if _, err := run(metric.NewHost(root, time.Now()), args); err != nil {
			t.Fatal(err)
		}
	}
	file := filepath.Join(root, "home/user/.config/autostart/Mail.desktop")
	there := func() bool { _, err := os.Stat(file); return err == nil }
	do(setStartup, metric.Args{"id": "Mail", "on": true})
	if !there() {
		t.Fatal("it doesn't start at login")
	}
	do(uninstall, metric.Args{"id": "Mail"})
	if there() {
		t.Error("the login still opens it")
	}
	// What somebody wrote themselves stays.
	if err := os.WriteFile(file, []byte("[Desktop Entry]\nType=Application\nName=Mail\nExec=mine\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	do(uninstall, metric.Args{"id": "Mail"})
	if !there() {
		t.Error("a file of the user's own is gone")
	}
}

// Several terminals of one name are told apart by where they are.
func TestLikeProgramsHaveTheirFolder(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	in := map[string]string{"1": h.Home("Work/a"), "2": h.Home(""), "3": "/srv/b (deleted)", "4": "/x", "5": "/y", "6": "/y", "7": "/z"}
	var rows []metric.Row
	for pid, name := range map[string]string{"1": "agent", "2": "agent", "3": "agent", "4": "single", "5": "same", "6": "same", "7": "agent", "8": "agent"} {
		dir := filepath.Join(root, "proc", pid)
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
		if folder := in[pid]; folder != "" {
			if err := os.Symlink(folder, dir+"/cwd"); err != nil {
				t.Fatal(err)
			}
		}
		rows = append(rows, metric.Row{"pid": pid, "name": "x" + pid, "app": name, "own": pid != "7"})
	}
	tellApart(h, rows)
	got := map[any]any{}
	for _, row := range rows {
		if folder, ok := row["folder"]; ok {
			got[row["pid"]] = folder
		}
	}
	if want := map[any]any{"1": "~/Work/a", "2": "~", "3": "/srv/b"}; !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
}

func TestArrange(t *testing.T) {
	root := machine(t, "before")
	file := filepath.Join(root, "hyprland.json")
	text, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	said := map[string]json.RawMessage{}
	if err := json.Unmarshal(text, &said); err != nil {
		t.Fatal(err)
	}
	// Beside the built-in one, of 1440 by 960 points, one that stands upright, and two without a place.
	said["monitors all"] = json.RawMessage(`[
		{"name": "eDP-1", "width": 2256, "height": 1504, "scale": 1.5667},
		{"name": "DP-1", "width": 3840, "height": 2160, "x": 1440, "scale": 2, "transform": 1, "mirrorOf": "none"},
		{"name": "DP-2", "width": 1920, "height": 1080, "scale": 1, "disabled": true},
		{"name": "DP-3", "width": 1920, "height": 1080, "scale": 1, "mirrorOf": "eDP-1"}]`)
	if text, err = json.Marshal(said); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, text, 0o644); err != nil {
		t.Fatal(err)
	}
	want := "Displays: DP-1=1440x0 eDP-1=0x0 → DP-1=0x-960 eDP-1=1080x0"
	if got := rearranged(metric.NewHost(root, time.Now()), "eDP-1=1080x0 DP-1=0x-960"); got != want {
		t.Errorf("it logs %q, not %q", got, want)
	}
	for to, want := range map[string]string{
		"eDP-1=0x0 DP-1=1440x0":           "",
		"DP-1=0x-960 eDP-1=1080x0":        "",
		"eDP-1=0x0 DP-1=1400x0":           "eDP-1 and DP-1 would overlap",
		"eDP-1=0x0 DP-1=1500x0":           "each display must touch another one",
		"eDP-1=0x0 DP-1=1440x960":         "each display must touch another one", // at a corner
		"eDP-1=0x0":                       "the connected displays have changed",
		"eDP-1=0x0 eDP-1=1440x0":          "the connected displays have changed",
		"eDP-1=0x0 DP-2=1440x0":           "the connected displays have changed",
		"eDP-1=0x0 DP-1=1440x0;reboot":    `"DP-1=1440x0;reboot" is no place`,
		"eDP-1=0x0 DP-1=":                 `"DP-1=" is no place`,
		"eDP-1=0x0 DP-1=99999999999999x0": `"DP-1=99999999999999x0" is no place`,
	} {
		_ = os.Remove(filepath.Join(root, "did"))
		h := metric.NewHost(root, time.Now())
		got := ""
		if err := place(h, to); err != nil {
			got = err.Error()
		}
		if got != want {
			t.Errorf("%s: %q, not %q", to, got, want)
		}
		did := strings.TrimSpace(strings.Join(h.Did(), "\n"))
		if ran := did == "omarchy-hyprland-monitor-layout "+to; ran != (want == "") {
			t.Errorf("%s ran %q", to, did)
		}
	}
}

func TestOwner(t *testing.T) {
	root := t.TempDir()
	for name, text := range map[string]string{
		"etc/passwd":    "root:x:0:0::/root:/bin/sh\nsystemd-resolve:x:974:974::/:/bin/nologin\nsystemd-timesync:x:973:973::/:/bin/nologin\n",
		"proc/5/status": "Name:\tresolved\nUid:\t974\t974\t974\t974\n",
		"proc/6/status": "Name:\tnobody knows\nUid:\t61000\t61000\t61000\t61000\n",
	} {
		file := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for pid, want := range map[string]string{"5": "systemd-resolve", "6": "account 61000", "7": ""} {
		if got := owner(h, pid); got != want {
			t.Errorf("process %s is of %q, not %q", pid, got, want)
		}
	}
}

func TestInReach(t *testing.T) {
	for networks, want := range []string{"No networks are in range.", "One network is in range.", "2 networks are in range."} {
		if got := inReach(networks); got != want {
			t.Errorf("%d: %q, not %q", networks, got, want)
		}
	}
}

func TestProcessorName(t *testing.T) {
	for told, want := range map[string]string{
		" AMD RYZEN AI MAX+ 395 w/ Radeon 8060S":          "AMD RYZEN AI MAX+ 395",
		"AMD Ryzen 7 7840U w/ Radeon  780M Graphics":      "AMD Ryzen 7 7840U",
		"AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx":   "AMD Ryzen 5 3500U",
		"AMD Ryzen 9 5950X 16-Core Processor            ": "AMD Ryzen 9 5950X",
		"Intel(R) Core(TM) i7-10700K CPU @ 3.80GHz":       "Intel Core i7-10700K",
		"13th Gen Intel(R) Core(TM) i7-1360P":             "13th Gen Intel Core i7-1360P",
		"Intel(R) Core(TM) Ultra 7 155H":                  "Intel Core Ultra 7 155H",
		"Snapdragon X Elite":                              "Snapdragon X Elite",
		"QEMU Virtual CPU version 2.5+":                   "QEMU Virtual CPU version 2.5+",
		"Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz":       "Intel Xeon CPU E5-2680 v4",
		"AMD Athlon(tm) II X2 250 Processor":              "AMD Athlon II X2 250",
		"Intel(R) Processor 300":                          "Intel Processor 300",
		"Processor":                                       "Processor",
	} {
		if got := processorName(told); got != want {
			t.Errorf("%q is called %q, not %q", told, got, want)
		}
	}
}

func TestFirmwareDate(t *testing.T) {
	for date, want := range map[string]string{
		"07/08/2026": "2026-07-08",
		"12/31/09":   "2009-12-31",
		"2024-05-01": "2024-05-01",
		"31/12/2026": "31/12/2026",
		"May 2024":   "May 2024",
	} {
		if got := firmwareDate(date); got != want {
			t.Errorf("%s is written %s, not %s", date, got, want)
		}
	}
}

func TestDriveProblem(t *testing.T) {
	const off = ". Copy what matters off it soon."
	for _, c := range []struct {
		warnings     []any
		health, says string
	}{
		{nil, "Good", ""},
		{[]any{"temperature"}, "Too hot", "Fast One is too hot"},
		{[]any{"spare"}, "Failing: its spare space is used up", "Fast One is failing: its spare space is used up" + off},
		{
			[]any{"temperature", "degraded", "readonly"}, "Failing: it has had many errors, nothing can be written to it",
			"Fast One is failing: it has had many errors, nothing can be written to it" + off,
		},
		{[]any{"pmr_readonly"}, "Failing: pmr readonly", "Fast One is failing: pmr readonly" + off},
	} {
		health := nvmeHealth(c.warnings)
		if says := driveProblem(metric.Row{"model": "Fast One", "health": health}); health != c.health || says != c.says {
			t.Errorf("%v: %q, %q", c.warnings, health, says)
		}
	}
	for health, want := range map[string]string{"Failing": "This drive is failing" + off, "It doesn't say": ""} {
		if says := driveProblem(metric.Row{"model": "", "health": health}); says != want {
			t.Errorf("%q: %q", health, says)
		}
	}
}

// The icon of a program is that of its own app, not of a web app that opens it with an address.
func TestProgramLooks(t *testing.T) {
	root := t.TempDir()
	write := func(file, text string) {
		t.Helper()
		if err := errors.Join(os.MkdirAll(filepath.Dir(root+file), 0o755), os.WriteFile(root+file, []byte(text), 0o644)); err != nil {
			t.Fatal(err)
		}
	}
	apps, pictures := "/usr/share/applications/", "/usr/share/icons/hicolor/64x64/apps/"
	mail, browser := pictures+"mail.png", pictures+"browser.png"
	write(mail, "")
	write(browser, "")
	check := func(want look, names ...string) {
		t.Helper()
		if got := programLooks(metric.NewHost(root, time.Now()))(names...); got != want {
			t.Errorf("%q is %+v, not %+v", names, got, want)
		}
	}
	write(apps+"a-mail.desktop", "[Desktop Entry]\nName=Mail\nIcon=mail\nExec=chromium --app=https://mail.example --new-window\n")
	check(look{"", mail}, "chromium") // Not called after what it was opened for.
	write(apps+"browser.desktop", "[Desktop Entry]\nName=Chromium Browser\nIcon=browser\nExec=/usr/bin/chromium %U\n")
	check(look{"Chromium Browser", browser}, "chromium")
	check(look{"Chromium Browser", browser}, "Web Content", "chromium")
	// By what else it is called, and never what only runs others.
	write(apps+"com.example.Chrome.desktop", "[Desktop Entry]\nName=Chrome\nIcon=mail\nExec=/usr/bin/chrome-stable\n")
	write(apps+"script.desktop", "[Desktop Entry]\nName=Script\nIcon=mail\nExec=bash -c thing\nStartupWMClass=Thing\n")
	write(apps+"nothing.desktop", "[Desktop Entry]\nName=Nothing\nExec=nvim %F\n")
	check(look{"Chrome", mail}, "", "chrome")
	check(look{"Script", mail}, "thing")
	write(apps+"portal.desktop", "[Desktop Entry]\nName=Portal\nIcon=mail\nExec=/usr/lib/portal-gtk\nNoDisplay=true\n")
	check(look{"", mail}, "portal-gtk")
	for _, name := range []string{"bash", "nvim", "claude"} {
		check(look{}, name)
	}
	// A coding agent is opened by Omarchy, which isn't the agent.
	write(apps+"omarchy-agent-claude.desktop", "[Desktop Entry]\nName=Claude Code\nIcon=mail\nExec=omarchy-agent --agent claude\n")
	check(look{"Claude Code", mail}, "claude")
	check(look{"Claude Code", mail}, "", "claude")
	check(look{}, "omarchy")
	// One that the menu has twice hides one of them.
	write(apps+"com.example.Surf.desktop", "[Desktop Entry]\nName=Surf\nIcon=mail\nExec=/usr/bin/surf-stable %U\nNoDisplay=true\n")
	check(look{"", mail}, "surf")
	write(apps+"surf-stable.desktop", "[Desktop Entry]\nName=Example Surf\nIcon=mail\nExec=/usr/bin/surf-stable %U\n")
	check(look{"Example Surf", mail}, "surf")
	check(look{"Example Surf", mail}, "surf-stable")
	// A web app that is hidden is not the browser.
	write(apps+"notes.desktop", "[Desktop Entry]\nName=Notes\nIcon=mail\nExec=surf-stable --app=x\nNoDisplay=true\n")
	check(look{"", mail}, "notes")
}

// Keys do several things at once if these are bound alike, not if one is for another mode, for when
// the keys are held, or for when they are let go.
func TestSharedShortcuts(t *testing.T) {
	root := t.TempDir()
	binds := `{"binds": [
		{"modmask": 8, "key": "TAB", "description": "Next"},
		{"modmask": 8, "key": "tab", "description": "Raise"},
		{"modmask": 8, "key": "TAB", "description": "Let go", "release": true},
		{"modmask": 8, "key": "TAB", "description": "Hold", "longPress": true},
		{"modmask": 8, "key": "TAB", "description": "Resize", "submap": "resize"},
		{"modmask": 9, "key": "TAB", "description": "Previous"}]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(binds), 0o644); err != nil {
		t.Fatal(err)
	}
	rows, err := shortcuts(metric.NewHost(root, time.Now()))
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]string{"Next": "Raise", "Raise": "Next", "Let go": "", "Hold": "", "Resize": "", "Previous": ""}
	if len(rows) != len(want) {
		t.Fatalf("%d shortcuts", len(rows))
	}
	for _, row := range rows {
		if row["also"] != want[row["does"].(string)] {
			t.Errorf("%v also does %q", row["does"], row["also"])
		}
	}
}

// The desktop's command ends a recording that is running, which nobody asks for who wants to begin one.
func TestRecordingIsNotEndedByAnother(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	if recording(h) {
		t.Fatal("a recording runs")
	}
	if err := os.MkdirAll(filepath.Join(root, "commands"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "commands", "omarchy-capture-screenrecording --status"), nil, 0o644); err != nil {
		t.Fatal(err)
	}
	if !recording(h.Fresh()) {
		t.Fatal("no recording runs")
	}
	all := metric.Actions()
	record := all[slices.IndexFunc(all, func(a metric.Action) bool { return a.Name == "capture.record" })]
	if _, err := record.Run(h.Fresh(), metric.Args{"fullscreen": true}); err == nil || !strings.Contains(err.Error(), "already") {
		t.Errorf("another begins: %v", err)
	}
}

// What is heard in a recording is as it was set, and no recording starts while that can't be known.
func TestRecordingSound(t *testing.T) {
	all := metric.Actions()
	record := all[slices.IndexFunc(all, func(a metric.Action) bool { return a.Name == "capture.record" })]
	const desktop, microphone = " --with-desktop-audio", " --with-microphone-audio"
	for setting, want := range map[string]string{
		"": desktop, `{"capture.recording_sound": "none"}`: "", `{"capture.recording_sound": "microphone"}`: microphone,
		`{"capture.recording_sound": "both"}`: desktop + microphone, "{broken": "refused",
		`{"capture.recording_webcam": "large"}`:                                   desktop + " --with-webcam --webcam-size=large",
		`{"capture.recording_webcam": "none", "capture.recording_sound": "none"}`: "",
	} {
		root := t.TempDir()
		h := metric.NewHost(root, time.Now())
		file := filepath.Join(root, h.Home(".config/atmos/atmosd.json"))
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if setting != "" {
			if err := os.WriteFile(file, []byte(setting), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		_, err := record.Run(h, metric.Args{"fullscreen": false})
		if want == "refused" {
			if err == nil {
				t.Errorf("%s: it records", setting)
			}
			continue
		}
		ran := strings.Join(h.Did(), "\n")
		if !strings.HasSuffix(ran, "omarchy-capture-screenrecording"+want) {
			t.Errorf("%s: ran %q, want%s", setting, ran, want)
		}
	}
}

// Only what has a picture is a webcam, and none is opened to find out.
func TestHasWebcam(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	for _, step := range []struct {
		device, noted string
		want          bool
	}{{"", "", false}, {"0", "E:ID_V4L_CAPABILITIES=:\n", false}, {"1", "", false}, {"2", "E:ID_V4L_CAPABILITIES=:capture:\n", true}} {
		if step.device != "" {
			for file, text := range map[string]string{"sys/class/video4linux/video" + step.device + "/dev": "81:" + step.device + "\n", "run/udev/data/c81:" + step.device: step.noted} {
				file = filepath.Join(root, file)
				if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
					t.Fatal(err)
				}
				if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
					t.Fatal(err)
				}
			}
		}
		if got := hasWebcam(h.Fresh()); got != step.want {
			t.Errorf("with device %q: %t", step.device, got)
		}
	}
}

func TestHardwareForm(t *testing.T) {
	root := t.TempDir()
	dir := filepath.Join(root, "sys/class/dmi/id")
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for number, want := range map[string]string{"9": "Laptop", "10": "Laptop", "31": "Laptop", "3": "Desktop", "35": "Mini PC", "13": "All-in-one", "2": "", "1": ""} {
		if err := os.WriteFile(filepath.Join(dir, "chassis_type"), []byte(number+"\n"), 0o644); err != nil {
			t.Fatal(err)
		}
		got, err := hardwareForm(metric.NewHost(root, time.Now()))
		if got != want || (err == nil) != (want != "") {
			t.Errorf("%s is %q, %v", number, got, err)
		}
	}
}

// What takes the most memory may be idle, and is listed all the same.
func TestBusiestHasTheHeaviest(t *testing.T) {
	var all []metric.Row
	for i := range 60 {
		memory := 1.0
		if i == 50 || i == 3 {
			memory = 100
		}
		all = append(all, metric.Row{"pid": fmt.Sprint(i), "memory": memory + float64(60-i)/100})
	}
	got := busiest(all, 40, 5)
	if len(got) != 41 || got[40]["pid"] != "50" || got[0]["pid"] != "0" {
		t.Errorf("%d rows, the last is %v", len(got), got[len(got)-1])
	}
	if got := busiest(all[:7], 40, 5); len(got) != 7 {
		t.Errorf("%d of 7", len(got))
	}
}

func TestAudible(t *testing.T) {
	silent := strings.Repeat("\x02\x00\xfe\xff", saidLong/4)
	at := func(i int) string { return silent[:i] + "\x00\xf0" + silent[i+2:] }
	for name, c := range map[string]struct {
		sound string
		ok    bool
	}{
		"silence": {silent, false}, "a voice": {at(saidLong / 2), true}, "a crackle at the start": {at(100), false}, "no recording": {"", false},
	} {
		if err := audible(c.sound); (err == nil) != c.ok {
			t.Errorf("%s: %v", name, err)
		}
	}
}

// The time zone is the one that is set now, not the one that atmosd was started in.
func TestChangesAreDated(t *testing.T) {
	root := t.TempDir()
	at := float64(time.Date(2026, 1, 5, 23, 30, 0, 0, time.UTC).UnixMilli())
	when := func() any {
		rows := []metric.Row{{"at": at}}
		dated(metric.NewHost(root, time.Now()), rows)
		return rows[0]["when"]
	}
	if got := when(); got != "Mon 5 Jan 2026, 23:30" {
		t.Errorf("without a time zone: %v", got)
	}
	zone, err := os.ReadFile("/usr/share/zoneinfo/Asia/Tokyo")
	if err != nil {
		t.Skip("no time zones here")
	}
	if err := errors.Join(os.MkdirAll(filepath.Join(root, "etc"), 0o755), os.WriteFile(filepath.Join(root, "etc/localtime"), zone, 0o644)); err != nil {
		t.Fatal(err)
	}
	if got := when(); got != "Tue 6 Jan 2026, 08:30" {
		t.Errorf("in Tokyo: %v", got)
	}
}

// What NetworkManager says, as omarchy-network-wifi passes it on, is told in plain words.
func TestWhyANetworkWasNotJoined(t *testing.T) {
	for _, c := range []struct {
		said, want string
		typed      bool
	}{
		{"Connection activation failed: Secrets were required, but not provided", "the password is incorrect", true},
		{"Connection activation failed: No valid secrets", "the saved password is incorrect. Forget this network, then connect to it again", false},
		{"Connection activation failed: The Wi-Fi network could not be found", "no network called Attic is in range", true},
		{"Timeout expired (28 seconds)", "the network didn't respond. It may be too far away", true},
		{"omarchy-network-wifi: network 'Attic' requires credentials (pass --password-stdin or --identity)", "a password is required for this network", false},
		{"omarchy-network-wifi: no Wi-Fi interface found", "omarchy-network-wifi: no Wi-Fi interface found", true},
	} {
		if got := notJoined(errors.New(c.said), "Attic", c.typed); got.Error() != c.want {
			t.Errorf("%q is told as %q, not %q", c.said, got, c.want)
		}
	}
	if notJoined(nil, "Attic", true) != nil {
		t.Error("a network that was joined has a problem")
	}
	for password, fine := range map[string]bool{"1234567": false, "12345678": true, " 12345678": false, strings.Repeat("a", 64): true, strings.Repeat("a", 65): false, "åååååååå": true} {
		if (wifiPassword(password) == nil) != fine {
			t.Errorf("%q: %v", password, wifiPassword(password))
		}
	}
}

// A VPN that needs something typed asks for it in a terminal window, and one that fails says why. The programs are
// made up, and there are no others.
func TestSwitchingAVPN(t *testing.T) {
	const goesOn = "Continue in the terminal window that opens."
	const terminal = "systemd-run --user --quiet --collect --property=ExitType=cgroup -- omarchy-launch-floating-terminal-with-presentation "
	for _, c := range []struct {
		id            string
		on            bool
		fails, state  string
		want, problem string
		last          string
	}{
		{"0a-1", true, "", "", "", "", "nmcli connection up uuid 0a-1"},
		{"0a-1", true, "Error: Connection activation failed: Secrets were required, but not provided", "", goesOn, "", terminal + "nmcli --ask connection up uuid 0a-1"},
		{"0a-1", true, "Error: Connection activation failed: No valid secrets", "", goesOn, "", terminal + "nmcli --ask connection up uuid 0a-1"},
		{"0a; reboot", true, "Error: No valid secrets", "", "", "No valid secrets", "nmcli connection up uuid 0a; reboot"},
		{"0a-1", true, "Error: Connection activation failed: The VPN service 'org.freedesktop.NetworkManager.openvpn' was not installed.", "", "", "the NetworkManager plugin for this kind of VPN is not installed", ""},
		{"0a-1", true, "Error: Connection activation failed: The base network connection was interrupted", "", "", "a VPN needs a network connection. Connect to a network first", ""},
		{"0a-1", true, "Error: Connection activation failed: The connection attempt timed out", "", "", "the VPN server didn't respond", ""},
		{"0a-1", true, "Error: Connection activation failed: The VPN service stopped unexpectedly", "", "", "the VPN program stopped. Its settings may be wrong", ""},
		{"0a-1", false, "Error: '0a-1' is not an active connection.\nError: no active connection provided.", "", "", "", "nmcli connection down uuid 0a-1"},
		{"tailscale", true, "", "Stopped", "", "", "tailscale up"},
		{"tailscale", true, "", "NeedsLogin", goesOn, "", terminal + "sudo tailscale up"},
		{"tailscale", false, "", "NeedsLogin", "", "", "tailscale down"},
		{"tailscale", true, "", "NeedsMachineAuth", "", "this machine has to be approved first, in the admin console of Tailscale", ""},
		{"tailscale", true, "", "off", "", "", "systemctl start tailscaled.service; tailscale up"},
		{"tailscale", true, "Access denied: checkprefs access denied\n\nUse 'sudo tailscale up'.\nTo not require root, use 'sudo tailscale set --operator=$USER' once.", "Stopped", "", "", "pkexec DIR/tailscale up"},
	} {
		dir := t.TempDir()
		t.Setenv("PATH", dir)
		put := func(name, script string) {
			t.Helper()
			log := "#!/bin/sh\n[ \"$1\" = status ] || [ \"$1\" = show ] || echo \"" + name + " $*\" >> " + dir + "/did\n"
			if err := os.WriteFile(filepath.Join(dir, name), []byte(log+script), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		fail := ""
		if c.fails != "" {
			fail = "printf '%s\\n' \"" + strings.ReplaceAll(c.fails, "$", "\\$") + "\" >&2\nexit 1\n"
		}
		put("nmcli", fail)
		answers := "echo '{\"BackendState\":\"" + c.state + "\"}'"
		if c.state == "off" {
			answers = "[ -e " + dir + "/up ] && echo '{\"BackendState\":\"Stopped\"}'"
		}
		put("tailscale", `if [ "$1" = status ]; then `+answers+"; exit; fi\n"+fail)
		put("systemctl", `if [ "$1" = show ]; then echo ActiveState=inactive; exit; fi`+"\n: > "+dir+"/up\n")
		put("pkexec", "")
		put("systemd-run", "")
		said, err := switchVPN(metric.NewHost("", time.Now()), metric.Args{"id": c.id, "on": c.on})
		problem := ""
		if err != nil {
			problem = err.Error()
		}
		if said != c.want || problem != c.problem {
			t.Errorf("%s %v, %q: said %q, %q", c.id, c.on, c.fails, said, problem)
		}
		did, _ := os.ReadFile(filepath.Join(dir, "did"))
		all := strings.Split(strings.TrimSpace(strings.ReplaceAll(string(did), dir, "DIR")), "\n")
		last := all[len(all)-1]
		if c.state == "off" {
			last = strings.Join(all, "; ")
		}
		if c.last != "" && last != c.last {
			t.Errorf("%s %v, %q: ran %q", c.id, c.on, c.fails, last)
		}
	}
}

// Both lists of apps say the same of one that the system itself starts at login, also once somebody has turned
// that off.
func TestAppsThatTheSystemStarts(t *testing.T) {
	root := t.TempDir()
	put := func(file, text string) {
		t.Helper()
		if err := os.MkdirAll(filepath.Dir(root+file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(root+file, []byte("[Desktop Entry]\nType=Application\n"+text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for _, id := range []string{"on", "off", "gnome", "never"} {
		put("/usr/share/applications/"+id+".desktop", "Name="+id+"\n")
	}
	for _, id := range []string{"on", "off", "gnome"} {
		more := map[string]string{"gnome": "OnlyShowIn=GNOME;\n"}[id]
		put("/etc/xdg/autostart/"+id+".desktop", "Name="+id+"\nExec=sh\n"+more)
	}
	h := metric.NewHost(root, time.Now())
	put(strings.TrimPrefix(h.Home(".config/autostart/off.desktop"), root), "Hidden=true\n")
	rows, err := installedApps(h)
	if err != nil {
		t.Fatal(err)
	}
	got := map[string]bool{}
	for _, row := range rows {
		got[row["id"].(string)] = row["at_login"].(bool)
	}
	if want := map[string]bool{"on": true, "off": false, "gnome": false, "never": false}; !maps.Equal(got, want) {
		t.Errorf("they start at login: %v, not %v", got, want)
	}
}

// Tailscale is listed also while it can't be connected, and says why.
func TestTailscaleSaysWhatItNeeds(t *testing.T) {
	const asked = "commands/tailscale status --json --peers=false"
	for _, c := range []struct {
		answer, unit string
		installed    bool
		listed       bool
		needs        any
	}{
		{`{"BackendState":"Stopped"}`, "", true, true, nil},
		{`{"BackendState":"NeedsLogin"}`, "", true, true, "Not signed in"},
		{`{"BackendState":"NeedsMachineAuth"}`, "", true, true, "Not approved yet"},
		{"", "ActiveState=inactive\n", true, true, "Not running"},
		{"", "ActiveState=active\n", true, true, nil},
		{"", "", false, false, nil},
	} {
		root := machine(t, "before")
		if err := os.Remove(filepath.Join(root, asked)); err != nil {
			t.Fatal(err)
		}
		put := func(file, text string) {
			t.Helper()
			if err := os.WriteFile(filepath.Join(root, file), []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if c.answer != "" {
			put(asked, c.answer)
		}
		if c.unit != "" {
			put("commands/systemctl show tailscaled.service -p LoadState,ActiveState,UnitFileState", c.unit)
		}
		if c.installed {
			put("usr/bin/tailscale", "")
		}
		rows, err := vpns(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		i := slices.IndexFunc(rows, func(r metric.Row) bool { return r["id"] == "tailscale" })
		if (i >= 0) != c.listed || c.listed && rows[i]["needs"] != c.needs {
			t.Errorf("%+v: %v", c, rows)
		}
	}
}
