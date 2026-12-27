package metrics

import (
	"os"
	"path/filepath"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAdaptersAreCalledWhatPeopleCallThem(t *testing.T) {
	told := func(out string) (all []string) {
		for _, row := range adapters(out) {
			all = append(all, row["kind"].(string)+" "+row["name"].(string)+" "+row["state"].(string))
		}
		return all
	}
	device := func(name, kind, state string) string {
		return "GENERAL.DEVICE:" + name + "\nGENERAL.TYPE:" + kind + "\nGENERAL.STATE:" + state + "\nGENERAL.CONNECTION:\nGENERAL.HWADDR:\n\n"
	}
	wifi := device("wlan0", "wifi", "20 (unavailable)")
	for _, state := range []string{"20 (unavailable)", "30 (disconnected)", "10 (unmanaged)"} {
		if got := told(wifi + device("p2p-dev-wlan0", "wifi-p2p", state)); !slices.Equal(got, []string{"Wi-Fi wlan0 unavailable"}) {
			t.Errorf("%s: %q", state, got)
		}
	}
	got := told(device("p2p-wlan0-0", "wifi-p2p", "100 (connected)") + device("cdc-wdm0", "gsm", "30 (disconnected)") + device("odd0", "macsec", "100 (connected)"))
	want := []string{"Wi-Fi Direct p2p-wlan0-0 connected", "Mobile broadband cdc-wdm0 disconnected", "macsec odd0 connected"}
	if !slices.Equal(got, want) {
		t.Errorf("got %q, want %q", got, want)
	}
}

// Docker is asked for the names of its networks only while it runs, as asking would start it.
func TestDockerNetworksHaveTheirNames(t *testing.T) {
	root := machine(t, "before")
	write := func(name, text string) {
		t.Helper()
		file := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	device := func(name string) string {
		return "GENERAL.DEVICE:" + name + "\nGENERAL.TYPE:bridge\nGENERAL.STATE:100 (connected (externally))\nGENERAL.CONNECTION:" + name + "\n\n"
	}
	write("commands/nmcli -t -f GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,GENERAL.HWADDR,IP4.ADDRESS device show",
		device("br-18b85740fde2")+device("br-9ad9e8b7f2eb")+device("docker0"))
	write("commands/docker -H unix:___run_docker.sock network ls --format {{.ID}} {{.Name}}",
		"ffefbb8d9200 bridge\n18b85740fde2 shop_default\n")
	names := func() (all []any) {
		rows, err := interfaces(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		for _, row := range rows {
			all = append(all, row["network"])
		}
		return all
	}
	if got := names(); !slices.Equal(got, []any{nil, nil, nil}) {
		t.Errorf("not running: %v", got)
	}
	write("run/docker.pid", "4242\n")
	if got := names(); !slices.Equal(got, []any{nil, nil, nil}) {
		t.Errorf("ended without a trace: %v", got)
	}
	write("run/docker.pid", "77\n")
	if got := names(); !slices.Equal(got, []any{"shop_default", nil, nil}) {
		t.Errorf("running: %v", got)
	}
}
