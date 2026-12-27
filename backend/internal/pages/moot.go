package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
)

// moots are why the value of a setting isn't what counts now, by the setting.
var moots = map[string]func(machine.Machine) string{
	"capture.recording_sound": unheard,
	"security.drive_encryption": func(m machine.Machine) string {
		if now, known := m.Text("security.passwordless_start"); known && now != "Off" {
			return "Doesn't protect your files while the machine starts without a password."
		}
		return ""
	},
	"appearance.wallpaper_intros": func(m machine.Machine) string {
		return when(m.Off("windows.animations"), "Not played while Animations is off on the Windows page.")
	},
	"windows.corners": func(m machine.Machine) string {
		return when(m.On("windows.no_gaps"), "Always sharp while gaps and borders are removed.")
	},
	"windows.single_square": func(m machine.Machine) string {
		return when(m.Is("windows.layout", "floating"), "Not used while the tiling layout is Floating.")
	},
	"windows.transparency": func(m machine.Machine) string {
		return when(unblurred(m, "windows.transparency"), "Glassy doesn't blur while Blur is turned off.")
	},
	// Not the position of the bar: what is opened with a shortcut still appears on that side.
	"bar.background": func(m machine.Machine) string {
		return first(hiddenBar(m), when(unblurred(m, "bar.background"), unblurredHere))
	},
	"bar.height":     hiddenBar,
	"bar.width":      hiddenBar,
	"bar.week_start": hiddenBar,
	"bar.clock": func(m machine.Machine) string {
		return first(when(barUpright(m), acrossOnly), hiddenBar(m))
	},
	"bar.clock_side": func(m machine.Machine) string {
		return first(when(barAcross(m), uprightOnly), hiddenBar(m))
	},
	"dock.position": hiddenDock,
	"dock.background": func(m machine.Machine) string {
		return first(hiddenDock(m), when(unblurred(m, "dock.background"), unblurredHere))
	},
	"idle.dim": func(m machine.Machine) string {
		return first(awake(m), when(before(m, "idle.suspend", "idle.dim"), "Never dims, because the machine suspends first."))
	},
	// Omarchy shows no screensaver on a locked screen.
	"idle.screensaver": func(m machine.Machine) string {
		return first(awake(m),
			when(before(m, "idle.lock", "idle.screensaver"), "Never starts, because the screen locks first."),
			when(before(m, "idle.suspend", "idle.screensaver"), "Never starts, because the machine suspends first."))
	},
	// Who set a time for the lock has to know that the screen isn't locked.
	"idle.lock":               awake,
	"idle.suspend":            awake,
	"tweaks.dirty_ratio":      func(m machine.Machine) string { return when(m.Is("tweaks.dirty_ratio", 0.0), fixed) },
	"tweaks.dirty_background": func(m machine.Machine) string { return when(m.Is("tweaks.dirty_background", 0.0), fixed) },
}

const (
	fixed         = "Currently a fixed size. Changing this sets a percentage of memory."
	unblurredHere = "Glassy doesn't blur while Blur is off on the Windows page."
)

// moot is why the value of a setting isn't what counts now, which its row says in place of what it is for.
func moot(m machine.Machine, setting string) string {
	if why, ok := moots[setting]; ok {
		return why(m)
	}
	return ""
}

func when(so bool, says string) string {
	if so {
		return says
	}
	return ""
}

// first is the first that says something.
func first(all ...string) string {
	for _, says := range all {
		if says != "" {
			return says
		}
	}
	return ""
}

func hiddenBar(m machine.Machine) string {
	return when(m.Off("bar.visible"), "Not visible while the bar is hidden.")
}

func hiddenDock(m machine.Machine) string {
	return when(m.Is("dock.visibility", "off"), "Not used while the dock is never shown.")
}

func awake(m machine.Machine) string {
	return when(m.On("idle.stay_awake"), "Has no effect while Stay awake is turned on.")
}

// unblurred is whether what is chosen to look like glass is only see-through. The dock is glassy by itself, too.
func unblurred(m machine.Machine, setting string) bool {
	return m.Is(setting, "glassy", "auto") && m.Off("windows.blur")
}

// before is whether the one time is over before the other, which then never comes. Zero is never.
func before(m machine.Machine, one, other string) bool {
	early, _ := m.Number(one)
	late, _ := m.Number(other)
	return early > 0 && late > early
}

// unheard is why the microphone won't be heard in recordings that are to have it.
func unheard(m machine.Machine) string {
	if !m.Is("capture.recording_sound", "microphone", "both") {
		return ""
	}
	return first(
		when(m.Lacks("audio.microphone_muted", "microphone"), "No microphone is connected."),
		when(m.On("audio.microphone_muted"), "Your microphone is muted on the Sound page."),
		when(m.Is("audio.microphone_volume", 0.0), "Your microphone volume is 0% on the Sound page."))
}
