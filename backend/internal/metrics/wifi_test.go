package metrics

import (
	"errors"
	"strings"
	"testing"
)

func TestInReach(t *testing.T) {
	for networks, want := range []string{"No networks are in range.", "One network is in range.", "2 networks are in range."} {
		if got := inReach(networks); got != want {
			t.Errorf("%d: %q, not %q", networks, got, want)
		}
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
