package metrics

import (
	"strings"
	"testing"
)

func TestWhatADisplaySays(t *testing.T) {
	has := offered("(prot(monitor)type(LCD)model(PA32QCV)cmds(01 02 03)vcp(02 04 12 14(04 05 08 0E) 16 60(0F 11 15) 62 D6(01 05))mccs_ver(2.2)asset_eep(32))")
	if len(has) != 8 || strings.Join(has["60"], " ") != "0f 11 15" {
		t.Errorf("%v", has)
	}
	if offered("nothing") != nil {
		t.Error("codes of nothing")
	}
	now := answers("VCP 12 C 80 100\nVCP 14 CNC x00 x0f x00 x05\nVCP 60 SNC x11\nVCP 87 ERR\nVCP 62 CNC x01 x00 x00 xff\n")
	if now["12"] != (vcp{80, 100}) || now["14"].now != 5 || now["60"].now != 0x11 || now["62"] != (vcp{255, 256}) || len(now) != 4 {
		t.Errorf("%v", now)
	}
}
