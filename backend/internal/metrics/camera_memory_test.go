package metrics

import (
	"strings"
	"testing"
)

// Most webcams forget everything once they are unplugged.
func TestAWebcamIsToldAgain(t *testing.T) {
	root := machine(t, "before")
	h := hostOf(root)
	writeAt(t, root, "/home/user/"+lensFile, `{"0c45_Integrated_Camera_01": {"white_balance_temperature": "5000", "white_balance_automatic": "0", "zoom_absolute": "150"}, "gone": {"gain": "3"}}`)
	all := cameras(h)
	if len(all) != 1 {
		t.Fatal(all)
	}
	if err := tellCamera(h, all[0]); err != nil {
		t.Fatal(err)
	}
	want := []string{
		"v4l2-ctl -d /dev/video0 --set-ctrl zoom_absolute=150", "v4l2-ctl -d /dev/video0 --set-ctrl white_balance_automatic=0",
		"v4l2-ctl -d /dev/video0 --set-ctrl white_balance_temperature=5000",
	}
	if got := strings.Join(h.Did(), "\n"); got != strings.Join(want, "\n") {
		t.Errorf("it was told\n%s", got)
	}
}
