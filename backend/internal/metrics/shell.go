package metrics

import (
	"encoding/json"
	"fmt"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	shellConfig   = ".config/omarchy/shell.json"
	shellStyle    = ".config/omarchy/shell.toml"
	shellDefaults = omarchyShare + "config/omarchy/shell.json"
)

// flipped writes a switch whose command can only flip it. The engine calls it only for a change.
func flipped(command, off string) func(*Host, bool) error {
	return func(h *Host, on bool) error {
		if !h.Exists(h.Home(omarchyState+off)) == on {
			return nil
		}
		return h.Run(command)
	}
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
