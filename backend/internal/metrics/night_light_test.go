package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// What Atmos writes for the night goes again without a trace, and what is there besides stays.
func TestNightLightIsScheduled(t *testing.T) {
	const day = "profile {\n    time = 7:00 # up\n    identity = true\n}\n"
	const mine = "# atmos:night-light\nprofile {\n    time = 20:00\n    temperature = 4000\n}\n# atmos:night-light end\n"
	const whole = "# atmos:night-light\nprofile {\n    time = 07:00\n    identity = true\n}\nprofile {\n    time = 20:00\n    temperature = 4000\n}\n# atmos:night-light end\n"
	for what, c := range map[string]struct{ had, has, label, back string }{
		"Omarchy's file": {"# Nothing\n" + day + "# profile {\n#     time = 20:00\n#     temperature = 4000\n# }\n", mine, "20:00 to 07:00", ""},
		"no file":        {"", whole, "20:00 to 07:00", ""},
		"another end":    {strings.Replace(day, "7:00", "22:30", 1), mine, "20:00 to 22:30", ""},
		"no last line":   {strings.TrimSuffix(day, "\n"), mine, "20:00 to 07:00", day},
		"an earlier one": {day + strings.Replace(mine, "20:00", "18:00", 1), mine, "20:00 to 07:00", day},
	} {
		root := t.TempDir()
		file, on := filepath.Join(root, "home/user", sunsetFile), filepath.Join(root, "home/user", sunsetOn)
		for path, text := range map[string]string{file: c.had, on: "", filepath.Join(root, "usr/bin/hyprsunset"): ""} {
			if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, []byte(text), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		h := metric.NewHost(root, time.Now())
		had := ourSunset.ReplaceAllString(c.had, "")
		if err := scheduleNightLight(h, "20:00"); err != nil {
			t.Fatalf("%s: %v", what, err)
		}
		text, _ := os.ReadFile(file)
		if want := strings.TrimSuffix(had, "\n"); !strings.HasPrefix(string(text), want) || !strings.HasSuffix(string(text), c.has) {
			t.Errorf("%s: %q", what, text)
		}
		// The color goes with the slider, and only in what Atmos wrote.
		if err := scheduleWarmth(h, 3200); err != nil {
			t.Fatalf("%s: %v", what, err)
		}
		warmer, _ := os.ReadFile(file)
		if want := strings.TrimSuffix(string(text), c.has) + strings.Replace(c.has, "4000", "3200", 1); string(warmer) != want {
			t.Errorf("%s: %q", what, warmer)
		}
		others, start, err := sunsetPlan(h.Fresh())
		if label := start + " to " + endOf(start, others); err != nil || label != c.label {
			t.Errorf("%s: %q, %v", what, label, err)
		}
		if err := scheduleNightLight(h.Fresh(), noSchedule); err != nil {
			t.Fatalf("%s: %v", what, err)
		}
		if c.back == "" {
			c.back = had
		}
		if text, _ := os.ReadFile(file); string(text) != c.back {
			t.Errorf("%s: %q is left of %q", what, text, c.had)
		}
	}
}

// Whoever wrote times of their own keeps them.
func TestAScheduleOfOnesOwnIsLeftAlone(t *testing.T) {
	root := machine(t, "before")
	file := filepath.Join(root, "home/user", sunsetFile)
	const own = "profile {\n  time = 21:00\n  temperature = 5000\n}\n"
	if err := os.WriteFile(file, []byte(own), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := scheduleNightLight(metric.NewHost(root, time.Now()), "20:00"); err == nil {
		t.Error("it was written over")
	}
	if err := scheduleWarmth(metric.NewHost(root, time.Now()), 3200); err != nil {
		t.Error(err)
	}
	if text, _ := os.ReadFile(file); string(text) != own {
		t.Errorf("%q", text)
	}
}
