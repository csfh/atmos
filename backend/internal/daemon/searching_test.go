package daemon

import (
	"testing"
)

// results is the list of what a search answered, each as a map.
func results(t *testing.T, c *client, query string) []map[string]any {
	t.Helper()
	reply := c.reply(t, `{"op":"search","key":"`+query+`"}`)
	result, _ := reply["result"].(map[string]any)
	var out []map[string]any
	for _, one := range result["results"].([]any) {
		out = append(out, one.(map[string]any))
	}
	return out
}

func TestSearchAnswersWhatItFinds(t *testing.T) {
	c := madeUp(t)
	found := results(t, c, "wifi")
	if len(found) == 0 || found[0]["page"] != "network" || found[0]["label"] != "Network" {
		t.Errorf("wifi finds %v", found)
	}
	if found[0]["kind"] != "page" {
		t.Errorf("the first result of wifi is %v, want a page", found[0]["kind"])
	}
	// An app of this machine is found by its name, and leads to its row on the page of the apps.
	if found := results(t, c, "firefox"); len(found) == 0 || found[0]["kind"] != "thing" || found[0]["page"] != "applications" {
		t.Errorf("firefox finds %v", found)
	}
	if got := results(t, c, "zzz"); len(got) != 0 {
		t.Errorf("zzz finds %v", got)
	}
}

func TestSearchOfOptionsFindsWhatTheMenuOffers(t *testing.T) {
	c := madeUp(t)
	options := func(query string) []any {
		t.Helper()
		reply := c.reply(t, `{"op":"search.options","key":"capture.screenshot_format","value":"`+query+`"}`)
		result, _ := reply["result"].(map[string]any)
		return result["options"].([]any)
	}
	if got := options("jpg"); len(got) != 1 || got[0].(map[string]any)["value"] != "jpg" {
		t.Errorf("jpg finds %v", got)
	}
	if got := options(""); len(got) != 3 {
		t.Errorf("a blank query finds %d options, want 3", len(got))
	}
	if reply := c.reply(t, `{"op":"search.options","key":"no.such.setting","value":"jpg"}`); reply["ok"] != false {
		t.Errorf("an unknown setting gave %v", reply)
	}
}

func TestSearchSaysWhatMatchesNothingAndWhatKeysAreFree(t *testing.T) {
	c := madeUp(t)
	reply := c.reply(t, `{"op":"search","key":"zzz"}`)
	result, _ := reply["result"].(map[string]any)
	if result["none"] != "Nothing matches “zzz”" || result["free"] != nil {
		t.Errorf("zzz says %v", result)
	}
	reply = c.reply(t, `{"op":"search","key":"super shift s"}`)
	result, _ = reply["result"].(map[string]any)
	if result["none"] != "No desktop shortcut uses Super + Shift + S" || result["free"] != true {
		t.Errorf("super shift s says %v", result)
	}
	// A shortcut with these keys is found by them, and nothing says it is free.
	found := results(t, c, "super q")
	if len(found) == 0 || found[0]["kind"] != "shortcut" || found[0]["keys"] != "Super + Shift + Q" {
		t.Errorf("super q finds %v", found)
	}
}

func TestSearchOfAThemeGivesItsColours(t *testing.T) {
	c := madeUp(t)
	found := results(t, c, "tokyo")
	if len(found) == 0 {
		t.Fatalf("tokyo finds nothing")
	}
	mark, _ := found[0]["mark"].(map[string]any)
	colors, _ := found[0]["colors"].(map[string]any)
	if mark["kind"] != "theme" || mark["of"] != "tokyo-night" || colors["dark"] != true {
		t.Errorf("tokyo is %v with colors %v", mark, colors)
	}
}

func TestSearchOfARowMenuFindsWhatThePickOffers(t *testing.T) {
	c := madeUp(t)
	c.openPage(t, "bar", "list dock.pinned")
	reply := c.reply(t, `{"id":5,"op":"search.options","key":"list dock.pinned","value":{"query":"fire","entry":"add"}}`)
	result, _ := reply["result"].(map[string]any)
	options, _ := result["options"].([]any)
	if len(options) != 1 || options[0].(map[string]any)["value"] != "firefox" {
		t.Errorf("fire in the dock menu finds %v", options)
	}
	if reply := c.reply(t, `{"id":6,"op":"search.options","key":"list nope x","value":null}`); reply["ok"] != false {
		t.Errorf("a menu of no row is answered: %v", reply)
	}
}

func TestAnOpenSearchFollowsWhatIsTyped(t *testing.T) {
	c := madeUp(t)
	c.ask(t, `{"id": 1, "op": "search.open", "key": ""}`)
	c.ask(t, `{"id": 2, "op": "search.open", "key": "firefox"}`)
	found := func(m map[string]any) bool {
		result, _ := m["result"].(map[string]any)
		all, _ := result["results"].([]any)
		return m["event"] == "found" && result["query"] == "firefox" && len(all) > 0 && all[0].(map[string]any)["kind"] == "thing"
	}
	for range 100 {
		if found(c.next(t)) {
			c.reply(t, `{"id": 3, "op": "search.close"}`)
			return
		}
	}
	t.Error("the app that is searched for was never found")
}

func TestTheSearchOfAListFollowsWhatIsTyped(t *testing.T) {
	c := madeUp(t)
	c.openPage(t, "keybindings", "list keys.shortcuts")
	for query, want := range map[string][2]int{"super q": {1, 0}, "undo": {0, 1}} {
		c.ask(t, `{"op":"pages.search","key":"list keys.shortcuts","value":"`+query+`"}`)
		found := c.event(t, "sought")
		rows := found["rows"].(map[string]any)
		had := [2]int{len(rows["list keys.shortcuts"].([]any)), len(rows["list window"].([]any))}
		if found["query"] != query || had != want || found["says"] != "1 result" {
			t.Errorf("%s finds %v", query, found)
		}
	}
}

func TestWhatFailedIsSaidAsASentence(t *testing.T) {
	refused := madeUp(t).reply(t, `{"id":3,"op":"search.options","key":"nope"}`)["error"].(map[string]any)
	if refused["message"] != "there is no menu nope" || refused["says"] != "There is no menu nope." {
		t.Errorf("it says %v", refused)
	}
}
