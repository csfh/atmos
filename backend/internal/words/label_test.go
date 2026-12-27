package words

import "testing"

func TestNamesAndAbbreviationsKeepTheirCapitalsInASentence(t *testing.T) {
	for label, within := range map[string]string{
		"Kernel version":              "kernel version",
		"IP address":                  "IP address",
		"DNS servers":                 "DNS servers",
		"SSH sign-in command":         "SSH sign-in command",
		"Wi-Fi":                       "Wi-Fi",
		"Omarchy version":             "Omarchy version",
		"Caps Lock key":               "Caps Lock key",
		"Turn on Num Lock at startup": "turn on Num Lock at startup",
		"Git name":                    "Git name",
		"Docker without a password":   "Docker without a password",
		"Secure Boot":                 "Secure Boot",
		"Security key":                "security key",
		"Do Not Disturb":              "Do Not Disturb",
		"":                            "",
	} {
		if got := Within(label); got != within {
			t.Errorf("Within(%q) = %q, want %q", label, got, within)
		}
	}
}

func TestAMenuIsNamedAfterWhatItOffers(t *testing.T) {
	for label, all := range map[string]string{"Time zone": "time zones", "DNS server": "DNS servers", "Fonts": "fonts"} {
		if got := Several(label); got != all {
			t.Errorf("Several(%q) = %q, want %q", label, got, all)
		}
	}
}
