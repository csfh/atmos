package metric

import "testing"

func TestComplaint(t *testing.T) {
	for printed, want := range map[string]string{
		"":                                  "",
		" \n\x1b[0m\n":                      "",
		"first\n\x1b[31;1mno sink\x1b[0m\n": "tool: no sink",
		"tool: no sink":                     "tool: no sink",
		"Error: Connection activation failed: Secrets were required.\n":                                                                  "Connection activation failed: Secrets were required.",
		"tool: Error: Connection activation failed: No valid secrets\nHint: use 'journalctl -xe NM_DEVICE=wlan0' to get more details.\n": "Connection activation failed: No valid secrets",
		"Hint: use another": "Hint: use another",
		"Job for a.service failed because the control process exited with error code.\nSee \"systemctl --user status a.service\" and \"journalctl --user -xeu a.service\" for details.\n": "Job for a.service failed because the control process exited with error code.",
		"A dependency job for a.service failed. See 'journalctl -xe' for details.\n":                                                                                                      "A dependency job for a.service failed.",
		"error: nothing to do": "tool: nothing to do",
		"Error:":               "tool: Error:",
		"\x1b]0;a title\x07Could not read the volume.\n\n": "Could not read the volume.",
		"10%\r50%\rdisk is full":                           "tool: disk is full",
		"Ångstrøm er ikke her":                             "Ångstrøm er ikke her",
		"Failed":                                           "tool: Failed",
	} {
		if got := complaint("tool", printed); got != want {
			t.Errorf("%q is told as %q, not %q", printed, got, want)
		}
	}
}
