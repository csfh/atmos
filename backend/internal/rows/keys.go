package rows

import "strings"

// mediaKeys are the keys that have one thing to do alone, with what is printed on them.
var mediaKeys = map[string]string{
	"AudioRaiseVolume": "Volume up", "AudioLowerVolume": "Volume down", "AudioMute": "Mute",
	"AudioMicMute": "Microphone mute", "AudioPlay": "Play", "AudioPause": "Pause", "AudioNext": "Next track",
	"AudioPrev": "Previous track", "MonBrightnessUp": "Brightness up", "MonBrightnessDown": "Brightness down",
	"KbdBrightnessUp": "Keyboard light up", "KbdBrightnessDown": "Keyboard light down",
	"KbdLightOnOff": "Keyboard light", "TouchpadToggle": "Touchpad", "TouchpadOn": "Touchpad on",
	"TouchpadOff": "Touchpad off", "Display": "Display", "Eject": "Eject", "PowerOff": "Power",
}

// keyNames is what is printed on a key, where the name that Linux has for it is not the one to read.
var keyNames = map[string]string{
	"Alt_L": "Left Alt", "Alt_R": "Right Alt", "Control_L": "Left Ctrl", "Control_R": "Right Ctrl",
	"Shift_L": "Left Shift", "Shift_R": "Right Shift", "Super_L": "Left Super", "Super_R": "Right Super",
}

// mediaKey is what is drawn on a key that is there for one thing alone, or empty for any other.
func mediaKey(key string) string { return mediaKeys[key] }

// keyName is what is printed on a key.
func keyName(key string) string {
	if name, ok := keyNames[key]; ok {
		return name
	}
	if name := mediaKey(key); name != "" {
		return name
	}
	return key
}

// lastKey is the key of a shortcut that isn't only held: the last of them.
func lastKey(keys string) string {
	if at := strings.LastIndex(keys, " + "); at >= 0 {
		return keys[at+len(" + "):]
	}
	return keys
}
