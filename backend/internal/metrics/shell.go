package metrics

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	shellConfig   = ".config/omarchy/shell.json"
	shellStyle    = ".config/omarchy/shell.toml"
	shellDefaults = omarchyShare + "config/omarchy/shell.json"
	dock          = "omarchy-dock"
)

func init() {
	Register(Choice{
		Name: "bar.position", Options: []string{"top", "bottom", "left", "right"}, On: configFile, Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return lineOf(h, shellConfig, "omarchy-bar", "position") },
		Write: func(h *Host, side string) error { return h.Run("omarchy-bar", "position", side) },
	})
	Register(Choice{
		Name: "bar.background", Options: []string{"none", "glassy", "opaque"}, On: configFile, Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return lineOf(h, shellConfig, "omarchy-bar", "background") },
		Write: func(h *Host, look string) error { return h.Run("omarchy-bar", "background", look) },
	})
	Register(Toggle{
		Name: "bar.visible", On: switchFiles, Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/bar-off")), nil },
		Write: func(h *Host, on bool) error { return h.Run("omarchy-toggle-bar", onOff(!on)) }, // it asks about hiding
	})
	for name, key := range map[string]string{"bar.height": "size-horizontal", "bar.width": "size-vertical"} {
		usual := map[string]float64{"bar.height": 26, "bar.width": 28}[name]
		Register(Level{
			Name: name, Unit: Pixels, Min: 20, Max: 48, On: styleFiles, Keep: NoHistory,
			Read: func(h *Host) (float64, error) {
				// The user's file wins over the theme's.
				for _, file := range []string{shellStyle, currentTheme + "shell.toml"} {
					text, err := h.Text(h.Home(file))
					if v, ok := tomlValue(text, "bar", key); err == nil && ok {
						return strconv.ParseFloat(v, 64)
					} else if err != nil {
						return 0, err
					}
				}
				return usual, nil
			},
			Write: func(h *Host, v float64) error {
				return h.Edit(h.Home(shellStyle), func(text string) (string, error) {
					return withTomlValue(text, "bar", key, luaValue(v)), nil
				})
			},
		})
	}
	for name, options := range map[string][]string{
		"position": {"top", "bottom", "left", "right"}, "visibility": {"always", "first-app", "hidden", "off"}, "background": {"auto", "none", "glassy"},
	} {
		Register(Choice{
			Name: "dock." + name, Options: options, On: configFile, Keep: NoHistory,
			Read: func(h *Host) (string, error) {
				if !h.Has(dock) {
					return "", Absent(noDock)
				}
				return lineOf(h, shellConfig, dock, name)
			},
			Write: func(h *Host, value string) error { return h.Run(dock, name, value) },
		})
	}
}

func init() {
	Register(Toggle{
		Name: "notifications.do_not_disturb", Keep: NoHistory,
		// The shell writes it down for its next start. What it says itself is right without that, too.
		On: Files(polled, omarchyState+"notifications/quiet.json"),
		Read: func(h *Host) (bool, error) {
			said, err := line(h, "omarchy-shell", "notifications", "isDnd")
			if err == nil && said != "on" && said != "off" {
				err = fmt.Errorf("the Omarchy shell gave an unexpected answer: %q", said)
			}
			return said == "on", err
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-shell", "notifications", "setDnd", onOff(on)) },
	})
	// The command waits until the new one is there. Many plugins take it a while.
	Offer(Action{Name: "bar.restart", Run: func(h *Host, _ Args) (string, error) {
		_, err := h.Do(Do{Name: "omarchy-restart-shell", Within: 3 * time.Minute})
		return "", err
	}})
	Offer(Action{Name: "notifications.test", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-notification-send", "Atmos", "This is what a notification looks like.")
	}})
	Offer(Action{Name: "notifications.clear", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-shell", "notifications", "dismissAll")
	}})
	// The last six of a day. Without any it shows a notification that says so.
	Offer(Action{Name: "notifications.show_recent", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-shell", "notifications", "showHistory")
	}})
	// Only the shell can clear it, which has all of it in memory and writes that over what is in its file.
	Offer(Action{Name: "capture.show_clipboard", Run: func(h *Host, _ Args) (string, error) {
		return "", summon(h, "omarchy.clipboard", "clipboard")
	}})
}

func init() {
	for name, key := range map[string]string{"idle.screensaver": "screensaver", "idle.lock": "lock"} {
		Register(Level{ // 0 is never
			Name: name, Unit: Seconds, Max: 3600, Step: 30, On: configFile, Keep: NoHistory,
			Read:  func(h *Host) (float64, error) { return shellNumber(h, "idle", key) },
			Write: func(h *Host, v float64) error { return setShell(h, "idle", key, v) },
		})
	}
	Register(Toggle{
		Name: "idle.stay_awake", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return h.Exists(h.Home(omarchyState + "indicators/stay-awake")), nil },
		Write: func(h *Host, on bool) error {
			return h.Run("omarchy-toggle-idle", map[bool]string{true: "stay-awake", false: "allow-idle"}[on])
		},
	})
	Register(Toggle{
		Name: "idle.screensaver_enabled", On: switchFiles, Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/screensaver-off")), nil },
		Write: flipped("omarchy-toggle-screensaver", "toggles/screensaver-off"),
	})
	Register(Toggle{
		Name: "idle.suspend_in_menu", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if h.Exists(sleepOff) {
				return false, Absent("Omarchy has turned sleep off on this machine")
			}
			return !h.Exists(h.Home(omarchyState + "toggles/suspend-off")), nil
		},
		Write: flipped("omarchy-toggle-suspend", "toggles/suspend-off"),
	})

}

func init() {
	Register(Toggle{
		Name: "displays.night_light", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			light, err := nightLight(h)
			return light.Enabled, err
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-toggle-nightlight") }, // only called when it differs
	})
	Register(Level{
		Name: "displays.night_light_temperature", Unit: Kelvin, Min: 2500, Max: 5900, Step: 100, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			switch light, err := nightLight(h); {
			case err != nil:
				return 0, err
			case !light.Enabled || light.Temperature == nil:
				return 0, Absent("night light is off")
			default:
				return *light.Temperature, nil
			}
		},
		Write: func(h *Host, v float64) error {
			if err := h.Run("hyprctl", "hyprsunset", "temperature", luaValue(v)); err != nil {
				return err
			}
			return scheduleWarmth(h, v)
		},
	})
	// Asking a screen over its cable takes a moment, so not often.
	Register(Level{
		Name: "displays.brightness", Unit: Percent, Min: 1, Max: 100, On: Every(15 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			said, err := line(h, "omarchy-brightness-display")
			if err != nil {
				return 0, err
			}
			v, err := strconv.ParseFloat(strings.TrimSuffix(said, "%"), 64)
			if err != nil {
				return 0, Absent("the screen doesn't report its brightness")
			}
			return v, nil
		},
		Write: func(h *Host, v float64) error {
			return h.Run("omarchy-brightness-display", "--no-osd", luaValue(v)+"%")
		},
	})
}

// flipped writes a switch whose command can only flip it. The engine calls it only for a change.
func flipped(command, off string) func(*Host, bool) error {
	return func(h *Host, on bool) error {
		if !h.Exists(h.Home(omarchyState+off)) == on {
			return nil
		}
		return h.Run(command)
	}
}

type nightLightState struct {
	Enabled     bool
	Temperature *float64
}

// nightLight asks Omarchy, unless nothing runs that could tint the screen. That is so on most machines for
// most of the day, and asking takes two programs each time.
func nightLight(h *Host) (light nightLightState, err error) {
	listening, err := h.Text("/proc/net/unix")
	if err == nil && listening != "" && !strings.Contains(listening, "/.hyprsunset.sock") {
		return light, nil
	}
	return light, askJSON(h, &light, "omarchy-toggle-nightlight", "--status")
}

// shellNumber is a number in the Omarchy shell's config, or its default.
func shellNumber(h *Host, section, key string) (float64, error) {
	for _, file := range []string{h.Home(shellConfig), shellDefaults} {
		text, err := h.Text(file)
		if err != nil {
			return 0, err
		}
		if text == "" {
			continue
		}
		var all map[string]json.RawMessage
		if err := json.Unmarshal([]byte(text), &all); err != nil {
			return 0, fmt.Errorf("%s: %w", file, err)
		}
		var values map[string]any
		_ = json.Unmarshal(all[section], &values)
		if v, ok := values[key].(float64); ok {
			return v, nil
		}
	}
	return 0, Absent("this version of Omarchy doesn't have this setting")
}

// setShell writes a value where Omarchy's own commands do, and tells the shell.
func setShell(h *Host, section, key string, value any) error {
	defaults, err := h.Text(shellDefaults)
	if err != nil {
		return err
	}
	err = h.Edit(h.Home(shellConfig), func(text string) (string, error) {
		if strings.TrimSpace(text) == "" {
			text = defaults
		}
		text, err := withJSON(text, value, section, key)
		if err != nil {
			return "", fmt.Errorf("~/%s is not valid JSON, so it was left alone: %w", shellConfig, err)
		}
		return text, nil
	})
	if err != nil {
		return err
	}
	return h.Run("omarchy-shell", "shell", "reloadConfig")
}

// summon has the shell open one of its plugins.
func summon(h *Host, plugin, called string) error {
	said, err := h.Do(Do{Name: "omarchy-shell", Args: []string{"shell", "summon", plugin}})
	if err != nil {
		return err
	}
	return summoned(said, called)
}

// summoned is what the shell says after it was asked to open one of its plugins, which is no failure to it.
func summoned(said, plugin string) error {
	if strings.TrimSpace(said) == "unknown" {
		return fmt.Errorf("Omarchy's %s plugin is turned off", plugin)
	}
	return nil
}
