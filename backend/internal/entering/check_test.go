package entering

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/view"
)

// dialog is a dialog of fields that a button asks for.
func dialog(title string, fields ...view.Field) view.Dialog {
	return view.Dialog{Title: title, Button: "Add", Fields: fields}
}

func TestAFieldThatIsLeftEmptyIsAskedFor(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Add a variable", view.Field{Name: "name", Label: "Name"}, view.Field{Name: "value", Label: "Value"}),
		Does:   view.Run("environment.set", nil, "environment.set"),
		Typed:  map[string]string{"name": " ", "value": "x"},
	}
	out := Check(m, ask)
	if note := out.Fields["name"]; note.Text != "Enter a name." || !note.Error || !note.Lacks {
		t.Errorf("name says %+v", note)
	}
	if out.Call != nil {
		t.Errorf("a call is made with a field missing: %v", out.Call)
	}
	ask.Typed = map[string]string{"name": "LANG", "value": "en_GB"}
	out = Check(m, ask)
	if out.Call == nil || argText(*out.Call, "name") != "LANG" || argText(*out.Call, "value") != "en_GB" {
		t.Fatalf("the call is %+v", out.Call)
	}
	if out.Button != "Add" || len(out.Fields) != 0 {
		t.Errorf("a new name says %+v with %q", out.Fields, out.Button)
	}
}

// What is typed for a name that is there already says what it replaces, and the button says so too.
func TestAVariableThatIsThereReplacesWhatItHolds(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Add a variable", view.Field{Name: "name", Label: "Name"}, view.Field{Name: "value", Label: "Value"}),
		Does:   view.Run("environment.set", nil, "environment.set"),
		Typed:  map[string]string{"name": "EDITOR", "value": "helix"},
	}
	out := Check(m, ask)
	if note := out.Fields["name"]; note.Text != "This replaces the current value, “nvim”." || note.Error {
		t.Errorf("the name says %+v", note)
	}
	if out.Button != "Replace" || out.Call == nil {
		t.Errorf("the button says %q, and the call is %v", out.Button, out.Call)
	}
	ask.Typed["name"] = "GITHUB_TOKEN"
	if note := Check(m, ask).Fields["name"]; note.Text != "This replaces the current value, which may be a password or key." {
		t.Errorf("a secret says %q", note.Text)
	}
}

// Saving a profile with the name of one replaces it, and the call says so.
func TestAProfileWithTheSameNameIsReplaced(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Save the current settings", view.Field{Name: "name", Label: "Name"}),
		Does:   view.Run("profiles.save", nil, "profiles.save"),
		Typed:  map[string]string{"name": "Day"},
	}
	out := Check(m, ask)
	if out.Fields["name"].Text != "This replaces the profile with the same name." || out.Button != "Replace" {
		t.Errorf("it says %+v with %q", out.Fields, out.Button)
	}
	if out.Call == nil || out.Call.Name != "profiles.update" {
		t.Errorf("the call is %v", out.Call)
	}
}

// Keys of a Compose sequence are checked against the others, and shown as the list writes them.
func TestSequenceKeysAreCheckedAgainstTheList(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Add a sequence", view.Field{Name: "keys", Label: "Keys"}, view.Field{Name: "text", Label: "Text"}),
		Does:   view.Run("input.add_compose", nil, "Space n"),
		Typed:  map[string]string{"keys": "SPACE n x", "text": "Ann"},
	}
	out := Check(m, ask)
	if out.Fields["keys"].Text != "The keys overlap with Space n, which type Ann." || out.Fields["keys"].Error {
		t.Errorf("the keys say %+v", out.Fields["keys"])
	}
	if out.Written["keys"] != "Space n x" || out.Call == nil {
		t.Errorf("the keys are written %q, and the call is %v", out.Written["keys"], out.Call)
	}
	ask.Typed["keys"] = "ms"
	if got := Check(m, ask).Fields["keys"].Text; got != "The keys m s already type 😄." {
		t.Errorf("ms says %q", got)
	}
}

// A shortcut is written as in the list, and what it is is said if it is taken.
func TestAShortcutIsWrittenAsInTheList(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Add a shortcut", view.Field{Name: "keys", Label: "Keys"}, view.Field{Name: "name", Label: "Name"}),
		Does:   view.Run("keys.add_shortcut", nil, "Super + Enter"),
		Typed:  map[string]string{"keys": "super enter", "name": "Shell"},
	}
	out := Check(m, ask)
	if out.Written["keys"] != "Super + Enter" || out.Fields["keys"].Text != "Super + Enter is in use already: Terminal." {
		t.Errorf("it says %+v, written %v", out.Fields, out.Written)
	}
	ask.Does = view.Run("keys.change_shortcut", view.Args{"was": "Super + Enter"}, "Super + Enter")
	if got := Check(m, ask).Fields["keys"]; got.Text != "" {
		t.Errorf("the shortcut that is changed says %+v", got)
	}
}

// A value of a slider is checked as the slider reads it, and written as the page would.
func TestAValueOfASliderIsChecked(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Idle lock", view.Field{Name: "value"}),
		Does:   view.Set("idle.lock", nil),
		Slide:  &view.Slide{Scale: scaleOf(t, "idle.lock"), Into: "value"},
		Typed:  map[string]string{"value": "7 min"},
	}
	out := Check(m, ask)
	if out.Written["value"] != "7 min" || out.Call == nil || out.Call.Value != 420.0 || out.Call.Key != "idle.lock" {
		t.Errorf("the value is %+v, with call %+v", out, out.Call)
	}
	ask.Typed["value"] = "soon"
	out = Check(m, ask)
	if note := out.Fields["value"]; note.Text != "Type a time, such as 7 min or 1 h 20 min." || !note.Error || out.Call != nil {
		t.Errorf("a wrong value says %+v, with call %v", note, out.Call)
	}
	ask.Typed["value"] = ""
	if note := Check(m, ask).Fields["value"]; note.Text != "Enter a value." || !note.Lacks {
		t.Errorf("an empty value says %+v", note)
	}
}

// A setting that is text is named by its dialog, and a field left out when it is optional is not sent.
func TestTextAndOptionalFields(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Change Git name", view.Field{Name: "value"}),
		Does:   view.Set("accounts.git_name", nil),
		Typed:  map[string]string{"value": ""},
	}
	if got := Check(m, ask).Fields["value"].Text; got != "Enter a Git name." {
		t.Errorf("an empty name says %q", got)
	}
	ask = Ask{
		Dialog: dialog("Add a reminder", view.Field{Name: "time", Label: "Time"}, view.Field{Name: "message", Label: "Message", Optional: true}),
		Does:   view.Run("notifications.add_reminder", nil),
		Typed:  map[string]string{"time": "30 min", "message": "  "},
	}
	out := Check(m, ask)
	args := argsOf(*out.Call)
	if _, ok := args["message"]; ok || args["time"] != "30 min" {
		t.Errorf("the arguments are %v", args)
	}
}

// A value that is typed beside a name that is a secret is hidden, and any other is shown.
func TestAValueNamedAsASecretIsHidden(t *testing.T) {
	m := machinetest.MadeUp()
	named := view.Field{Name: "value", Label: "Value", Named: true}
	ask := Ask{
		Dialog: dialog("Add a variable", view.Field{Name: "name", Label: "Name"}, named),
		Does:   view.Run("environment.set", nil, "environment.set"),
		Typed:  map[string]string{"name": "GH_TOKEN", "value": "abc"},
	}
	if out := Check(m, ask); !out.Hidden["value"] {
		t.Errorf("a token is shown: %+v", out.Hidden)
	}
	ask.Typed["name"] = "EDITOR"
	if out := Check(m, ask); out.Hidden["value"] {
		t.Errorf("an editor is hidden: %+v", out.Hidden)
	}
}

// What the preview shows is what atmosd will make of it, so of keys that it refuses there is none.
func TestOnlyKeysThatAreTakenArePreviewed(t *testing.T) {
	m := machinetest.MadeUp()
	for _, c := range []struct{ action, typed, want string }{
		{"keys.add_shortcut", "win+shift f7", "Super + Shift + F7"},
		{"keys.add_shortcut", "ctrl alt f7", ""}, // it switches to a text console
		{"input.add_compose", "omw", "o m w"},
		{"input.add_compose", "o", ""},
		{"input.add_compose", "abcdefghij", ""},
	} {
		ask := Ask{Dialog: dialog("Add", view.Field{Name: "keys"}), Does: view.Run(c.action, nil), Typed: map[string]string{"keys": c.typed}}
		if got := Check(m, ask).Written["keys"]; got != c.want {
			t.Errorf("%s of %q is previewed as %q", c.action, c.typed, got)
		}
	}
}

// A control of a device takes its number as text, typed as much as moved.
func TestANumberIsSentAsItsSliderSendsIt(t *testing.T) {
	ask := Ask{
		Dialog: dialog("Zoom", view.Field{Name: "to"}),
		Does:   view.Run("camera.set", view.Args{"id": "a zoom"}, "a zoom"),
		Slide:  &view.Slide{Scale: view.Scale{Min: 100, Max: 500, Step: 10}, Into: "to", AsText: true},
		Typed:  map[string]string{"to": "250"},
	}
	out := Check(machinetest.MadeUp(), ask)
	if out.Call == nil || argText(*out.Call, "to") != "250" || argText(*out.Call, "id") != "a zoom" {
		t.Errorf("it asks for %+v", out.Call)
	}
}

func TestADialogThatIsLeftAsItWasHasNothingToDo(t *testing.T) {
	m := machinetest.MadeUp()
	name := Ask{
		Dialog: dialog("Change hostname", view.Field{Name: "value", Now: "atlas"}), Does: view.Set("system.hostname", nil),
		Typed: map[string]string{"value": " atlas "},
	}
	if !Check(m, name).Same {
		t.Error("the same name is another")
	}
	name.Typed["value"] = "hermes"
	if Check(m, name).Same {
		t.Error("another name is the same")
	}
	volume := 65.0
	slide := view.Slide{Name: "Volume", Value: &volume, Scale: scaleOf(t, "audio.volume"), Does: view.Set("audio.volume", nil), Into: "value"}.Typed()
	ask := Ask{Dialog: *slide.Asks, Does: slide.Does, Slide: slide, Typed: map[string]string{"value": "65"}}
	if out := Check(m, ask); !out.Same || *out.Value != 65 {
		t.Errorf("65%% typed as 65 is %+v", out)
	}
	file := Ask{
		Dialog: view.File{Kind: "save", Title: "Save a report", Name: "report.md", Into: "file"}.ByPath(),
		Does:   view.Run("diagnostics.save", nil, "diagnostics.save"), Typed: map[string]string{"file": "~/report.md"},
	}
	if out := Check(m, file); out.Same || out.Call == nil {
		t.Errorf("a new file with the name that is suggested is %+v", out)
	}
	empty := Ask{Dialog: dialog("Add", view.Field{Name: "name", Optional: true}), Does: view.Run("a.b", nil), Typed: map[string]string{}}
	if Check(m, empty).Same {
		t.Error("something new is nothing to do")
	}
}
