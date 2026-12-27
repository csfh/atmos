package daemon

import "testing"

// A list of the open page gets a row, and the answer says which.
func TestAnAnswerSaysWhatWasAddedWhere(t *testing.T) {
	c := madeUp(t)
	c.reply(t, `{"id": 1, "op": "frame.open"}`)
	c.reply(t, `{"id": 2, "op": "pages.open", "key": "environment"}`)
	outcome := func(ask string) map[string]any {
		t.Helper()
		got := c.reply(t, ask)
		result, _ := got["result"].(map[string]any)
		out, _ := result["outcome"].(map[string]any)
		if got["ok"] != true || out == nil {
			t.Fatalf("%s gets %v", ask, got)
		}
		return out
	}
	set := func(value string) map[string]any {
		return outcome(`{"id": 3, "op": "actions.run", "key": "environment.set", "value": {"name": "ATMOS_TEST", "value": "` + value + `"}}`)
	}
	out := set("1")
	added, _ := out["added"].(map[string]any)
	if added["page"] != "environment" || added["key"] != "list environment.variables" || added["entry"] != "ATMOS_TEST" {
		t.Errorf("it was added at %v", added)
	}
	if out["heard"] != "ATMOS_TEST was added to the list" {
		t.Errorf("it says %v", out)
	}
	out = set("2")
	if added, _ := out["added"].(map[string]any); added["entry"] != "ATMOS_TEST" || out["heard"] != nil {
		t.Errorf("what was replaced says %v", out)
	}
}
