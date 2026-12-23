package metrics

import (
	"slices"
	"testing"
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
