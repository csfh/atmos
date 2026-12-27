package daemon

import "testing"

func TestAValueOfASliderIsReadAsItIsTyped(t *testing.T) {
	c := madeUp(t)
	got := c.reply(t, `{"op":"slider.read","key":"idle.lock","value":"7 min"}`)
	if got["ok"] != true || got["result"].(map[string]any)["value"] != 420.0 || got["result"].(map[string]any)["written"] != "7 min" {
		t.Errorf("7 min gave %v", got)
	}
	got = c.reply(t, `{"op":"slider.read","key":"idle.lock","value":"soon"}`)
	if got["ok"] != false || got["error"].(map[string]any)["code"] != "bad_request" {
		t.Errorf("soon gave %v", got)
	}
	if message := got["error"].(map[string]any)["message"]; message != "Type a time, such as 7 min or 1 h 20 min" {
		t.Errorf("soon says %v", message)
	}
	if got := c.reply(t, `{"op":"slider.read","key":"audio.muted","value":"7"}`); got["ok"] != false {
		t.Errorf("a toggle is read as a slider: %v", got)
	}
}

func TestADialogSaysWhatIsTypedInIt(t *testing.T) {
	c := madeUp(t)
	dialog := `{"title":"Add a variable","button":"Add","fields":[{"name":"name","label":"Name"},{"name":"value","label":"Value"}]}`
	check := func(typed string) map[string]any {
		t.Helper()
		got := c.reply(t, `{"op":"dialog.check","value":{"dialog":`+dialog+`,"does":{"op":"actions.run","name":"environment.set","key":"environment.set"},"typed":`+typed+`}}`)
		if got["ok"] != true {
			t.Fatalf("dialog.check gave %v", got)
		}
		return got["result"].(map[string]any)
	}
	empty := check(`{"name":"","value":"x"}`)
	if note := empty["fields"].(map[string]any)["name"].(map[string]any); note["text"] != "Enter a name." || note["error"] != true || empty["call"] != nil {
		t.Errorf("an empty name gave %v", empty)
	}
	there := check(`{"name":"EDITOR","value":"helix"}`)
	if there["button"] != "Replace" || there["call"].(map[string]any)["name"] != "environment.set" {
		t.Errorf("a name that is there gave %v", there)
	}
	shortcut := c.reply(t, `{"op":"dialog.check","value":{"dialog":{"title":"Add a shortcut","button":"Add","fields":[{"name":"keys","label":"Keys"}]},"does":{"op":"actions.run","name":"keys.add_shortcut","key":"keys.add_shortcut"},"typed":{"keys":"super enter"}}}`)
	result := shortcut["result"].(map[string]any)
	if written := result["written"].(map[string]any)["keys"]; written != "Super + Enter" {
		t.Errorf("the keys are written %v", written)
	}
	if note := result["fields"].(map[string]any)["keys"].(map[string]any); note["text"] != "Super + Enter is in use already: Terminal." {
		t.Errorf("the keys say %v", note)
	}
	if got := c.reply(t, `{"op":"dialog.check","value":{"dialog":{"title":"x","button":"x"},"typed":{}}}`); got["ok"] != false {
		t.Errorf("a dialog without a call gave %v", got)
	}
}
