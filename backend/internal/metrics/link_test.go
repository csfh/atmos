package metrics

import (
	"strings"
	"testing"
)

func TestTheSpeedOfTheCable(t *testing.T) {
	const both = "Settings for eth0:\n\tSupported link modes:   10baseT/Half\n\t                        2500baseT/Full\n\tLink partner advertised link modes:  1000baseT/Full\n\t                                     %s\n"
	for _, c := range [][3]string{
		{"2500", "2500baseT/Full", "2.5 Gb/s"},
		{"100", "2500baseT/Full", "100 Mb/s (up to 2.5 Gb/s, so check the cable)"},
		{"1000", "", "1 Gb/s (up to 2.5 Gb/s, but not at the other end)"},
	} {
		root := t.TempDir()
		writeAt(t, root, "/sys/class/net/eth0/operstate", "up\n")
		writeAt(t, root, "/sys/class/net/eth0/device/vendor", "x\n")
		writeAt(t, root, "/sys/class/net/eth0/speed", c[0]+"\n")
		writeAt(t, root, "/usr/bin/ethtool", "")
		writeAt(t, root, "/commands/ethtool eth0", strings.Replace(both, "%s", c[1], 1))
		if got, err := linkSpeed(hostOf(root)); got != c[2] || err != nil {
			t.Errorf("%q, %v", got, err)
		}
	}
}
