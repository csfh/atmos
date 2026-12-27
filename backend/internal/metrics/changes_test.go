package metrics

import (
	"errors"
	"fmt"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

type change struct {
	name string
	to   any // the value, or an action's arguments
}

type args = map[string]any

// changes is what is tried, one after another but each on a fresh machine. testdata/changes.txt
// has what each of them does: the commands it runs and the files it leaves different.
var changes = []change{
	{"accessibility.cursor_size", 32.0}, {"accessibility.high_contrast", true}, {"accessibility.reduce_motion", true}, {"accessibility.zoom", 1.5},
	{"accounts.full_name", "Other Name"}, {"accounts.git_name", "Other Name"}, {"accounts.git_name", ""}, {"accounts.git_email", "other@example.org"},
	{"appearance.accent", "red"}, {"appearance.dark", false}, {"appearance.font", "JetBrainsMono Nerd Font"}, {"appearance.icons", "Papercraft"},
	{"appearance.text_size", 15.0}, {"appearance.theme", "catppuccin-latte"}, {"appearance.wallpaper", "/home/user/.config/omarchy/backgrounds/tokyo-night/my_dog.jpg"}, {"appearance.wallpaper_intros", false},
	{"audio.input", "mic"}, {"audio.output", "speakers"}, {"displays.night_light_schedule", "20:00"}, {"audio.muted", false}, {"audio.microphone_muted", true}, {"audio.volume", 30.0}, {"audio.microphone_volume", 70.0},
	{"bar.background", "none"}, {"bar.position", "top"}, {"bar.visible", false}, {"bar.height", 28.0}, {"bar.width", 40.0}, {"bar.clock", "HH:mm"}, {"bar.clock_side", "HH\nmm"}, {"bar.week_start", "sunday"}, {"bar.week_start", "automatic"}, {"bar.weather_location", "Oslo"}, {"bar.weather_location", ""}, {"bar.weather_units", "imperial"}, {"bar.weather_units", "automatic"},
	{"dock.background", "glassy"}, {"dock.position", "left"}, {"dock.visibility", "off"}, {"dock.apps", "firefox, org.x.Paint"}, {"dock.apps", ""},
	{"battery.charge_limit", false}, {"bluetooth.powered", false},
	{"capture.recording_folder", "~/Clips"}, {"capture.recording_format", "webm"}, {"capture.recording_sound", "both"}, {"capture.recording_sound", "desktop"}, {"capture.recording_webcam", "small"}, {"capture.recording_webcam", "none"}, {"capture.screenshot_format", "jpg"}, {"capture.screenshot_folder", "/data/shots"},
	{"defaults.agent", "pi"}, {"defaults.agent", "local"}, {"defaults.browser", "chromium"}, {"defaults.editor", "nvim"}, {"defaults.terminal", "foot"},
	{"displays.brightness", 40.0}, {"displays.night_light", false}, {"displays.night_light_temperature", 3500.0},
	{"atmos.favorites", "sound bar"}, {"atmos.compact_sidebar", true}, {"atmos.chart_span", "month"}, {"atmos.list_orders", "software.packages 1"}, {"atmos.list_orders", "x; y"},
	{"idle.dim", 120.0}, {"idle.lock", 900.0}, {"idle.screensaver", 0.0}, {"idle.screensaver_enabled", true}, {"idle.stay_awake", false}, {"idle.suspend", 1800.0}, {"idle.suspend_in_menu", false},
	{"input.acceleration", "flat"}, {"input.caps_lock", "ctrl"}, {"input.disable_while_typing", false}, {"input.layout", "dk"}, {"input.left_handed", true},
	{"input.natural_scroll", true}, {"input.numlock", false}, {"input.repeat_delay", 300.0}, {"input.repeat_rate", 50.0}, {"input.scroll_factor", 1.5},
	{"input.sensitivity", 0.1}, {"input.tap_to_click", false}, {"input.touchpad_natural_scroll", false}, {"input.touchpad_scroll_factor", 0.5},
	{"history.collecting", false}, {"network.dns", "Google"}, {"network.wifi", false}, {"notifications.do_not_disturb", false}, {"power.profile", "balanced"},
	{"security.firewall", false}, {"security.ssh_server", false}, {"security.ssh_agent", true},
	{"system.automatic_updates", true}, {"system.formats", "en-US"}, {"system.hostname", "desk"}, {"system.language", "da"}, {"system.network_time", false}, {"system.timezone", "America/New_York"}, {"system.update_reminder", true},
	{"tweaks.cache_pressure", 50.0}, {"tweaks.crash_reports", false}, {"tweaks.dirty_background", 5.0}, {"tweaks.dirty_ratio", 10.0}, {"tweaks.dirty_ratio", 0.0},
	{"tweaks.file_watches", 1048576.0}, {"tweaks.swappiness", 10.0}, {"tweaks.trim", true},
	{"windows.animations", false}, {"windows.blur", false}, {"windows.blur_size", 8.0}, {"windows.border", 3.0}, {"windows.corners", "sharp"},
	{"windows.dim_inactive", true}, {"windows.no_gaps", true}, {"windows.gaps_in", 9.0}, {"windows.gaps_out", 20.0}, {"windows.inactive_opacity", 0.9}, {"windows.layout", "dwindle"}, {"windows.single_square", true},
	{"windows.resize_on_border", true}, {"windows.snap", true}, {"windows.blur_style", "4"}, {"windows.wobble", true}, {"windows.motion_blur", true}, {"windows.tearing", true},
	{"workspaces.move_pointer", false}, {"input.focus", "2"}, {"input.hide_pointer", 3.0}, {"input.middle_click_paste", true}, {"input.scroll_method", "on_button_down"}, {"input.scroll_method", "default"}, {"input.scroll_button", "274"},
	{"film.auto_hdr", "0"}, {"film.direct_scanout", "2"}, {"film.decoding", "auto"}, {"film.decoding", "no"}, {"film.audio_languages", "da, en"}, {"film.audio_languages", "da; rm"}, {"film.subtitle_languages", "pt-BR"},
	{"graphics.memory_limit", "default"}, {"graphics.memory_limit", "11"}, {"graphics.desktop_card", "0000:01:00.0"},
	{"audio.sample_rates", "44100 48000"}, {"audio.buffer", "256"}, {"audio.mono", true}, {"audio.mute_when_unplugged", true}, {"audio.mute_when_bluetooth_leaves", false}, {"audio.headset_microphone", false},
	{"power.boost", false}, {"power.boost", true}, {"power.light", "20"}, {"power.light", "auto"}, {"audio.buffer", "256; x"}, {"film.decoding", "no\nscript=x"},
	{"startup.kernel", "linux"}, {"startup.kernel", "x; reboot"}, {"startup.menu_time", 10.0}, {"startup.snapshots", 12.0},
	{"disks.log_size", "500M"}, {"disks.log_size", "1G\nx=1"}, {"memory.swap_compression", "zstd"}, {"network.dns_over_tls", "yes"},
	{"capture.share_rate", "30"}, {"capture.share_rate", "default"}, {"capture.remember_share", false},
	{"windows.shadow", true}, {"windows.transparency", "glassy"}, {"workspaces.back_and_forth", true}, {"workspaces.swipe", false},

	{"security.allow_docker", args{}}, {"security.restrict_docker", args{}}, {"accounts.password", args{}}, {"accounts.set_picture", args{"file": "/data/me.png"}},
	{"agents.connect", args{"id": "claude", "on": false}}, {"agents.connect", args{"id": "cursor-agent", "on": true}},
	{"agents.connect", args{"id": "copilot", "on": true}}, {"agents.connect", args{"id": "grok", "on": false}}, {"agents.connect", args{"id": "pi", "on": true}},
	{"agents.connect", args{"id": "opencode", "on": true}}, {"agents.connect", args{"id": "agy", "on": true}}, {"agents.connect", args{"id": "muse", "on": false}},
	{"camera.set", args{"id": "0c45_Integrated_Camera_01 zoom_absolute", "to": "150"}}, {"camera.set", args{"id": "0c45_Integrated_Camera_01 pan_absolute", "to": "-2.2"}},
	{"camera.set", args{"id": "0c45_Integrated_Camera_01 auto_exposure", "to": "off"}}, {"camera.set", args{"id": "0c45_Integrated_Camera_01 power_line_frequency", "to": "1"}},
	{"camera.set", args{"id": "0c45_Integrated_Camera_01 white_balance_temperature", "to": "5000"}}, {"camera.set", args{"id": "0c45_Integrated_Camera_01 zoom_absolute", "to": "900"}}, {"camera.set", args{"id": "gone zoom_absolute", "to": "100"}},
	{"graphics.set", args{"id": "0000:01:00.0 speed", "to": "high"}}, {"graphics.set", args{"id": "0000:01:00.0 workload", "to": "1"}}, {"graphics.set", args{"id": "0000:01:00.0 power_limit", "to": "120"}},
	{"graphics.set", args{"id": "0000:01:00.0 automatic_fan", "to": "off"}}, {"graphics.set", args{"id": "0000:01:00.0 fan_speed", "to": "50"}}, {"graphics.set", args{"id": "0000:01:00.0 reserved_memory", "to": "2"}}, {"graphics.set", args{"id": "0000:01:00.0 speed", "to": "fast"}},
	{"film.set_display", args{"id": "eDP-1 color", "to": "hdr"}}, {"film.set_display", args{"id": "eDP-1 color", "to": "default"}}, {"film.set_display", args{"id": "eDP-1 depth", "to": "10"}},
	{"film.set_display", args{"id": "eDP-1 variable_rate", "to": "2"}}, {"film.set_display", args{"id": "eDP-1 sdr_brightness", "to": "120"}}, {"film.set_display", args{"id": "eDP-1 profile", "to": "/home/user/.local/share/icc/Desk.icc"}},
	{"displays.set_control", args{"id": "eDP-1 contrast", "to": "60"}}, {"displays.set_control", args{"id": "eDP-1 preset", "to": "08"}}, {"displays.set_control", args{"id": "eDP-1 speaker_volume", "to": "10"}}, {"displays.set_control", args{"id": "eDP-1 input", "to": "11"}},
	{"hardware.set_usb", args{"id": "1532:00c3 wake", "to": "off"}}, {"hardware.set_usb", args{"id": "1532:00c3 saving", "to": "on"}}, {"hardware.set_usb", args{"id": "0c45:6713 saving", "to": "off"}}, {"hardware.set_usb", args{"id": "0c45:6713 saving", "to": "maybe"}},
	{"hardware.set_thunderbolt", args{"id": "52e58780-00e1 connects", "to": "manual"}}, {"hardware.set_thunderbolt", args{"id": "52e58780-00e1 connects", "to": "none"}}, {"hardware.set_thunderbolt", args{"id": "99e58780-00e1 connects", "to": "auto"}},
	{"network.set_control", args{"id": "aa-1 metered", "to": "yes"}}, {"network.set_control", args{"id": "aa-1 wake", "to": "magic"}}, {"network.set_control", args{"id": "aa-1 private_address", "to": "2"}}, {"network.set_control", args{"id": "bb-2 band", "to": "a"}},
	{"audio.set_card", args{"id": "alsa_card.usb-1 profile", "to": "pro-audio"}}, {"audio.set_card", args{"id": "alsa_card.usb-1 profile", "to": "output:iec958"}},
	{"apps.open", args{"id": "firefox"}}, {"atmos.show_log", args{}},
	{"appearance.add_theme", args{"address": "github.com/some/omarchy-blue-theme"}}, {"appearance.add_theme", args{"address": "x; reboot"}}, {"appearance.update_themes", args{}}, {"appearance.browse_themes", args{}},
	{"appearance.remove_theme", args{"slug": "dune"}}, {"appearance.remove_theme", args{"slug": "tokyo-night"}}, {"appearance.remove_theme", args{"slug": "../themes"}},
	{"appearance.add_icon_set", args{"address": "github.com/some/omarchy-flat-icons"}}, {"appearance.update_icon_sets", args{}}, {"appearance.remove_icon_set", args{"name": "Soft Blue"}}, {"appearance.remove_icon_set", args{"name": "Papercraft"}},
	{"apps.add_terminal", args{"name": "Dock", "command": "omarchy-dock --all"}},
	{"apps.add_web", args{"name": "Kalender für uns", "address": "example.com/calendar"}}, {"apps.uninstall", args{"id": "firefox"}}, {"apps.uninstall", args{"id": "Mail"}}, {"apps.uninstall", args{"id": "Docker"}}, {"apps.uninstall", args{"id": "org.x.Paint"}}, {"apps.uninstall", args{"id": "notes"}}, {"apps.uninstall", args{"id": "gone"}},
	{"apps.set_startup", args{"id": "firefox", "on": true}}, {"apps.set_startup", args{"id": "notes", "on": false}},
	{"apps.set_startup", args{"id": "tray", "on": true}}, {"apps.set_startup", args{"id": "keyring", "on": false}},
	{"dock.pin", args{"id": "firefox"}}, {"dock.pin", args{"id": "firefox", "at": 1.0}}, {"dock.pin", args{"id": "gone", "at": 0.0}}, {"dock.unpin", args{"id": "org.x.Paint"}}, {"dock.move", args{"id": "org.x.Paint", "at": 1.0}},
	{"bar.set_widget", args{"id": "omarchy.clock", "on": false}}, {"bar.set_widget", args{"id": "omarchy.clock", "on": true}}, {"bar.set_widget", args{"id": "omarchy.media", "on": true}},
	{"bar.set_widget", args{"id": "omarchy.spacer", "on": false}}, {"bar.set_widget", args{"id": "--help", "on": true}},
	{"input.add_compose", args{"keys": "omw", "text": `On my "way"`}}, {"input.change_compose", args{"was": "Space n", "keys": "space n", "text": "Anna"}},
	{"input.remove_compose", args{"keys": "Space n"}}, {"input.add_compose", args{"keys": "m s", "text": "ms"}},
	{"keys.add_shortcut", args{"keys": "super shift r", "name": "System monitor", "command": `xdg-terminal-exec -e "btop"`}},
	{"keys.add_shortcut", args{"keys": "super enter", "name": "Terminal", "command": "foot"}}, {"keys.remove_shortcut", args{"keys": "Super + Enter"}},
	{"keys.change_shortcut", args{"was": "Super + Enter", "keys": "super r", "name": "Terminal", "command": "foot"}},
	{"bar.add_plugin", args{}}, {"bar.update_plugins", args{}}, {"bar.remove_plugin", args{"id": "user.workspaces"}}, {"bar.remove_plugin", args{"id": "omarchy.clock"}},
	{"bluetooth.scan", args{}}, {"bluetooth.pair", args{"address": "00:00:00:00:00:04"}}, {"bluetooth.connect", args{"address": "00:00:00:00:00:01"}},
	{"bluetooth.disconnect", args{"address": "00:00:00:00:00:02"}}, {"bluetooth.forget", args{"address": "00:00:00:00:00:01"}},
	{"capture.record", args{"fullscreen": false}}, {"capture.screenshot", args{"area": "region"}}, {"capture.stop", args{}}, {"capture.text", args{}}, {"capture.qr", args{}}, {"capture.color", args{}},
	{"capture.open_folder", args{"recordings": false}}, {"capture.open_folder", args{"recordings": true}},
	{"diagnostics.copy", args{}}, {"diagnostics.save", args{"file": "~/atmos-report.md"}},
	{"disks.show_usage", args{}}, {"disks.show_usage", args{"path": "/"}}, {"disks.show_usage", args{"path": "/boot"}}, {"disks.show_usage", args{"path": "/home"}}, {"disks.eject", args{"device": "sdc"}}, {"disks.eject", args{"device": "sda"}}, {"disks.eject", args{"device": "nvme0n1"}},
	{"displays.arrange", args{"layout": "eDP-1=0x0"}},
	{"displays.identify", args{}}, {"displays.set_mode", args{"display": "eDP-1", "mode": "1920x1080@60"}},
	{"displays.set_rotation", args{"display": "eDP-1", "rotation": "90"}}, {"displays.set_scale", args{"display": "eDP-1", "scale": "2"}},
	{"drivers.update_firmware", args{}},
	{"environment.set", args{"name": "MOZ_LOG", "value": `a "b" \c`}}, {"environment.remove", args{"name": "OMARCHY_SCREENSHOT_DIR"}}, {"environment.edit", args{"name": "EDITOR"}},
	{"idle.show_screensaver", args{}}, {"idle.edit_screensaver", args{}}, {"idle.draw_screensaver", args{"file": "/data/me.png"}}, {"idle.restore_screensaver", args{}},
	{"notifications.add_reminder", args{"time": "05", "message": "Check the oven"}}, {"notifications.add_reminder", args{"time": "90"}}, {"notifications.add_reminder", args{"time": "02:30|14:30"}}, {"notifications.cancel_reminder", args{"unit": "omarchy-reminder-5m-1798170000"}},
	{"notifications.cancel_reminder", args{"unit": "omarchy-reminder-5m-1798170000", "message": "Check the oven", "at": 1798170300000.0}},
	{"notifications.cancel_reminder", args{"unit": "omarchy-reminder-9m-1798169740", "message": "Check the oven", "at": 1798170260000.0}},
	{"hooks.edit", args{"path": "theme-set"}}, {"hooks.remove", args{"path": "font-set.d/show.sample"}}, {"hooks.add", args{"event": "post-boot", "file": "~/.config/omarchy/hooks/theme-set"}}, {"hooks.add", args{"event": "../x", "file": "~/.bashrc"}}, {"hooks.remove", args{"path": "../omarchy.json"}}, {"hooks.open_folder", args{}}, {"hooks.set", args{"path": "font-set.d/show.sample", "on": true}}, {"hooks.set", args{"path": "theme-set", "on": false}},
	{"diagnostics.ignore", args{"name": "disk sda", "on": true}}, {"diagnostics.ignore", args{"name": "disk gone", "on": true}},
	{"diagnostics.notify_crashes", args{"name": "paint", "on": false}}, {"diagnostics.notify_crashes", args{"name": "-h", "on": true}}, {"diagnostics.diagnose_crash", args{"name": "paint"}},
	{"network.speed_test", args{}}, {"disks.speed_test", args{}}, {"disks.empty_trash", args{}}, {"network.vpn", args{"id": "0a", "on": true}}, {"network.vpn", args{"id": "tailscale", "on": false}},
	{"network.wifi_forget", args{"name": "Cafe"}}, {"network.wifi_join", args{"name": "Neighbour", "password": "not-in-the-command"}},
	{"network.wifi_join", args{"name": "Cafe"}}, {"network.wifi_join", args{"name": "Attic", "password": "not-in-the-command"}}, {"network.wifi_join", args{"name": "Neighbour", "password": "short"}}, {"network.wifi_leave", args{}}, {"network.wifi_scan", args{}},
	{"appearance.add_wallpaper", args{"file": "/data/me.png"}}, {"appearance.add_wallpaper", args{"file": "/data/my_dog.jpg"}},
	{"appearance.remove_wallpaper", args{"file": "/home/user/.config/omarchy/backgrounds/tokyo-night/my_dog.jpg"}}, {"atmos.reset", args{}}, {"audio.test", args{}}, {"audio.set_program_volume", args{"program": "Firefox", "volume": 30.0}}, {"audio.set_program_volume", args{"program": "mpv", "volume": 50.0}}, {"audio.set_program_volume", args{"program": "Gone", "volume": 50.0}}, {"audio.set_program_volume", args{"program": "mpv", "volume": 101.0}}, {"audio.mute_program", args{"program": "Firefox", "on": true}}, {"audio.mute_program", args{"program": "mpv", "on": false}}, {"audio.mute_program", args{"program": "Gone", "on": true}}, {"audio.test_microphone", args{}}, {"audio.restart", args{}}, {"bar.restart", args{}}, {"notifications.clear", args{}}, {"notifications.show_recent", args{}}, {"capture.show_clipboard", args{}}, {"network.wifi_share", args{}}, {"notifications.test", args{}},
	{"omafile.save", args{"file": "~/omafile.md"}}, {"omafile.use", args{"file": "/data/omafile.md", "check": true}}, {"omafile.use", args{"file": "/data/omafile.md", "check": false}},
	{"power.lock", args{}}, {"power.suspend", args{}}, {"power.restart", args{}}, {"power.log_out", args{}}, {"power.shut_down", args{}}, {"power.firmware", args{}}, {"power.hibernate", args{}}, {"power.set_up_hibernation", args{}}, {"power.remove_hibernation", args{}},
	{"profiles.save", args{"name": "Evening"}}, {"profiles.update", args{"name": "Day"}}, {"profiles.use", args{"name": "Night"}}, {"profiles.remove", args{"name": "Night"}},
	{"system.synchronize_clock", args{}},
	{"security.allow_passwordless_start", args{}}, {"security.stop_passwordless_start", args{}},
	{"security.passwordless_minutes", args{}}, {"security.remove_fingerprint", args{}}, {"security.remove_key", args{}},
	{"security.set_up_fingerprint", args{}}, {"security.set_up_key", args{}}, {"security.set_up_ssh", args{}},
	{"services.disable", args{"name": "sys-ok.service", "user": false}}, {"services.enable", args{"name": "usr-off.service", "user": true}},
	{"services.restart", args{"name": "sys-ok.service", "user": false}}, {"services.start", args{"name": "sys-off.service", "user": false}},
	{"services.log", args{"name": "sys-bad.service", "user": false}}, {"services.log", args{"name": `app-org.x\x2dy@autostart.service`, "user": true}},
	{"services.log", args{"name": "a'; reboot; '.service", "user": true}},
	{"services.stop", args{"name": "usr-ok.service", "user": true}},
	{"software.add", args{}}, {"software.check_updates", args{}}, {"software.remove", args{"name": "aether"}},
	{"system.boot_colors", args{}}, {"system.end_process", args{"pid": "77"}}, {"system.kill_process", args{"pid": "77"}},
	{"system.snapshot", args{}}, {"system.restore_snapshot", args{}}, {"system.update", args{}},
	{"system.set_channel", args{"channel": "edge"}}, {"system.set_channel", args{"channel": "stable"}}, {"system.set_channel", args{"channel": "dev"}},
	{"workspaces.assign", args{"workspace": "2", "display": "eDP-1", "persistent": false}}, {"workspaces.release", args{"workspace": "4"}},
	{"workspaces.set_layout", args{"workspace": "2", "layout": "floating"}}, {"workspaces.set_layout", args{"workspace": "3", "layout": "default"}},

	// What must be refused, before anything runs.
	{"accounts.full_name", "a:b"}, {"accounts.git_name", "A <b>"}, {"accounts.git_email", "nobody"}, {"accounts.git_email", "a b@c"}, {"system.hostname", "two words"}, {"windows.gaps_in", 400.0}, {"power.profile", "warp"},
	{"workspaces.set_layout", args{"workspace": "../x", "layout": "floating"}}, {"workspaces.set_layout", args{"workspace": "2", "layout": "master"}},
	{"notifications.add_reminder", args{"time": "soon"}}, {"notifications.add_reminder", args{"time": "0"}}, {"notifications.add_reminder", args{"time": "24:30"}}, {"notifications.cancel_reminder", args{"unit": "atmosd"}},
	{"notifications.cancel_reminder", args{"unit": "omarchy-reminder-9m-1798169000", "message": "Check the oven", "at": 1798169540000.0}},
	{"notifications.add_reminder", args{"time": "@1000", "message": "Check the oven"}}, {"notifications.add_reminder", args{"time": "@soon"}},
	{"idle.draw_screensaver", args{"file": "/etc/passwd"}}, {"accounts.set_picture", args{"file": "/etc/passwd"}}, {"appearance.add_wallpaper", args{"file": "/etc/passwd"}}, {"appearance.remove_wallpaper", args{"file": "/data/me.png"}},
	{"appearance.remove_wallpaper", args{"file": "/home/user/.config/omarchy/backgrounds/tokyo-night/gone.jpg"}}, {"appearance.add_wallpaper", args{"file": "/data/text.png"}},
	{"dock.pin", args{"id": "../x"}}, {"dock.unpin", args{"id": "--help"}}, {"dock.move", args{"id": "firefox", "at": 0.0}},
	{"apps.add_terminal", args{"name": "Mail", "command": "omarchy-dock"}}, {"apps.add_terminal", args{"name": "New", "command": "omarchy-dock; reboot"}},
	{"apps.add_web", args{"name": "Mail", "address": "example.com"}}, {"apps.add_web", args{"name": "a/b", "address": "example.com"}}, {"apps.add_web", args{"name": "New", "address": "file:///etc/passwd"}},
	{"apps.open", args{"id": "../x"}}, {"apps.set_startup", args{"id": "nothing", "on": true}},
	{"capture.screenshot", args{"area": "; reboot"}}, {"displays.set_scale", args{"display": "eDP-1", "scale": "9"}},
	{"displays.set_mode", args{"display": "DP-9", "mode": "1x1@1"}}, {"displays.set_brightness", args{"display": "eDP-1", "brightness": 40.0}},
	{"displays.set_brightness", args{"display": "eDP-1", "brightness": 0.0}}, {"displays.set_brightness", args{"display": "DP-9", "brightness": 40.0}},
	{"environment.set", args{"name": "LD_PRELOAD", "value": "x"}}, {"environment.set", args{"name": "A B", "value": "x"}},
	{"hooks.set", args{"path": "../../x", "on": true}}, {"diagnostics.notify_crashes", args{"name": "../x", "on": false}}, {"diagnostics.notify_crashes", args{"name": "..", "on": false}}, {"diagnostics.diagnose_crash", args{"name": "noisy"}}, {"diagnostics.save", args{"file": "/etc/passwd"}}, {"diagnostics.save", args{"file": "report.md"}}, {"diagnostics.edit", args{"file": "/home/user/.config/hypr/hyprland.lua"}}, {"omafile.save", args{"file": "/etc/passwd"}}, {"omafile.use", args{"file": "/etc/passwd", "check": true}},
	{"profiles.save", args{"name": "../x"}}, {"profiles.save", args{"name": "Day"}}, {"profiles.update", args{"name": "Evening"}}, {"services.stop", args{"name": "--now", "user": true}},
	{"services.stop", args{"name": "atmosd.service", "user": true}}, {"software.remove", args{"name": "a; reboot"}},
	{"system.kill_process", args{"pid": "1"}}, {"system.kill_process", args{"pid": "-5"}}, {"workspaces.assign", args{"workspace": `4" })`, "display": "eDP-1", "persistent": true}},
}

// effect is what an action says that it changes, and whether it says anything. It is asked before the action runs.
func effect(h *metric.Host, name string, given args) (does metric.Effect, says bool, err error) {
	for _, a := range metric.Actions() {
		if a.Name == name && a.Changes != nil {
			does, err = a.Changes(h, metric.Args(given))
			return does, true, err
		}
	}
	return does, false, nil
}

func toldOf(does metric.Effect) string {
	said := does.Of
	if does.Was != "" || does.Now != "" {
		said += ": " + does.Was + " → " + does.Now
	}
	if does.Trial {
		said += " (on trial)"
	}
	return said
}

func TestEveryChangeDoesWhatItShould(t *testing.T) {
	var out strings.Builder
	tried := map[string]bool{}
	for _, c := range changes {
		tried[c.name] = true
		root := machine(t, "before")
		put := func(path, text string) {
			_ = os.MkdirAll(filepath.Dir(root+path), 0o755)
			if err := os.WriteFile(root+path, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		put("/data/omafile.md", "Hello\n"+omafileStart+`{"windows.border": 7, "windows.gaps_in": 5, "security.firewall": false}`+omafileEnd+"\n")
		put("/data/me.png", "GIF8 a picture")
		put("/data/my_dog.jpg", "GIF8 another dog")
		put("/data/text.png", "Not a picture")
		put("/home/user/Shots/one.png", "A screenshot")
		was := t.TempDir()
		if msg, err := exec.Command("cp", "-a", root+"/.", was).CombinedOutput(); err != nil {
			t.Fatalf("%s", msg)
		}
		h := metric.NewHost(root, time.Date(2026, 12, 22, 12, 0, 0, 0, time.UTC))
		var said string
		var err error
		if given, action := c.to.(args); action {
			said, err = h.Act(c.name, given)
		} else {
			err = h.Change(c.name, c.to)
		}
		show := strings.NewReplacer(root, "")
		out.WriteString("## " + c.name + " " + strings.TrimPrefix(strings.ReplaceAll(show.Replace(fmt.Sprint(c.to)), "\n", " "), "map") + "\n")
		if err != nil {
			out.WriteString("refused: " + show.Replace(err.Error()) + "\n")
		}
		if given, action := c.to.(args); action && err == nil {
			does, says, refused := effect(metric.NewHost(was, h.Now), c.name, given)
			if refused != nil {
				t.Errorf("%s does it all the same: %v", c.name, refused)
			}
			if says {
				out.WriteString("changes: " + toldOf(does) + "\n")
			}
			if does.Undo != nil {
				with := strings.TrimPrefix(show.Replace(fmt.Sprint(does.Undo.With)), "map")
				out.WriteString("undo: " + does.Undo.Name + " " + with + "\n")
			}
			for _, secret := range []string{"password", "value"} {
				if text, _ := given[secret].(string); text != "" && (!does.Secret || strings.Contains(toldOf(does), text)) {
					t.Errorf("%s doesn't keep the %s to itself", c.name, secret)
				}
			}
		}
		if said != "" {
			out.WriteString("says: " + show.Replace(said) + "\n")
		}
		for _, line := range h.Did() {
			if strings.HasPrefix(line, "  <") {
				out.WriteString(line + "\n")
			} else if line != "" {
				out.WriteString("$ " + line + "\n")
			}
		}
		diff, _ := exec.Command("diff", "-rNU0", "--no-dereference", "--exclude=did", was, root).Output()
		for l := range strings.Lines(string(diff)) {
			switch {
			case strings.HasPrefix(l, "diff "):
				out.WriteString(strings.TrimPrefix(strings.Fields(l)[len(strings.Fields(l))-1], root) + "\n")
			case strings.HasPrefix(l, "--- "), strings.HasPrefix(l, "+++ "), strings.HasPrefix(l, "@@"):
			default:
				out.WriteString("  " + l)
			}
		}
		out.WriteString("\n")
	}
	for _, m := range metric.All() {
		if m.Write != nil && !tried[m.Name] {
			t.Errorf("%s can be changed, and no test does", m.Name)
		}
	}
	for _, a := range metric.Actions() {
		if !tried[a.Name] {
			t.Errorf("no test runs %s", a.Name)
		}
	}
	const file = "testdata/changes.txt"
	if *update {
		if err := os.WriteFile(file, []byte(out.String()), 0o644); err != nil {
			t.Fatal(err)
		}
		return
	}
	want, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	a, b := strings.Split(string(want), "\n## "), strings.Split(out.String(), "\n## ")
	for _, block := range b {
		if !slices.Contains(a, block) {
			t.Errorf("this is not what %s says:\n%s", file, block)
		}
	}
	if len(a) != len(b) {
		t.Errorf("%s has %d changes, and %d were tried", file, len(a), len(b))
	}
}

func TestOneKernelLineChanges(t *testing.T) {
	had := "# Written by Atmos.\nvm.swappiness = 10\nvm.dirty_ratio = 5\n"
	want := "# Written by Atmos.\nvm.dirty_ratio = 5\nvm.swappiness = 20\n"
	if got := withKernelLine(had, "vm.swappiness", "20"); got != want {
		t.Errorf("got %q", got)
	}
	if got := withKernelLine(had, "vm.dirty_ratio", ""); got != "# Written by Atmos.\nvm.swappiness = 10\n" {
		t.Errorf("without it: %q", got)
	}
}

// Of two files with the same setting the one that is later in the alphabet counts at the next start.
func TestKernelFileIsReadLast(t *testing.T) {
	for _, other := range []string{"99-omarchy-sysctl.conf", "99-omarchy-desktop.conf", "99-sysctl.conf", "my-own.conf"} {
		if filepath.Base(kernelFile) < other {
			t.Errorf("%s has the last word over %s", other, kernelFile)
		}
	}
}

// What the file had under its first name goes with it.
func TestKernelFileMoves(t *testing.T) {
	root := t.TempDir()
	early := filepath.Join(root, kernelEarly)
	if err := os.MkdirAll(filepath.Dir(early), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(early, []byte("# Written by Atmos.\nvm.swappiness = 10\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	if text, err := kernelText(h); err != nil || !strings.Contains(text, "vm.swappiness = 10") {
		t.Errorf("it begins with %q, %v", text, err)
	}
	if err := setKernel(h, "vm/vfs_cache_pressure", "50"); err != nil {
		t.Fatal(err)
	}
	did := strings.Join(h.Did(), "\n")
	if !strings.Contains(did, "rm -f "+kernelEarly) {
		t.Errorf("the early one stays: %s", did)
	}
}

// A wallpaper is copied once, and never over another one.
func TestAWallpaperReplacesNone(t *testing.T) {
	root := machine(t, "before")
	put := func(path, text string) {
		_ = os.MkdirAll(filepath.Dir(root+path), 0o755)
		if err := os.WriteFile(root+path, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	add := func(file string) {
		if _, err := h.Act("appearance.add_wallpaper", args{"file": file}); err != nil {
			t.Fatalf("%s: %v", file, err)
		}
	}
	own := "/home/user/.config/omarchy/backgrounds/tokyo-night/"
	put("/data/a/SEA.JPG", "\xff\xd8\xff one")
	put("/data/b/SEA.JPG", "\xff\xd8\xff two")
	put("/data/waves.mp4", "\x00\x00\x00\x20ftypisom")
	put("/data/waves.webm", "\x1a\x45\xdf\xa3 waves")
	for _, file := range []string{"/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/waves.mp4", "/data/waves.webm", own + "SEA.JPG"} {
		add(file)
	}
	names, err := h.List(own)
	if want := []string{"SEA-2.JPG", "SEA.JPG", "my_dog.jpg", "waves.mp4", "waves.webm"}; err != nil || !slices.Equal(names, want) {
		t.Errorf("%v %v", names, err)
	}
	if text, _ := h.Text(own + "SEA.JPG"); text != "\xff\xd8\xff one" {
		t.Errorf("the first one became %q", text)
	}
	if text, _ := h.Text(own + "SEA-2.JPG"); text != "\xff\xd8\xff two" {
		t.Errorf("the second one is %q", text)
	}
}

// The wallpaper that is shown goes only once another one is.
func TestAShownWallpaperIsReplacedFirst(t *testing.T) {
	defer func(was time.Duration) { switching = was }(switching)
	switching = 200 * time.Millisecond
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	dog := "/home/user/.config/omarchy/backgrounds/tokyo-night/my_dog.jpg"
	link := root + "/home/user/.local/state/omarchy/current/background"
	show := func(file string) {
		if err := errors.Join(os.Remove(link), os.Symlink(file, link)); err != nil {
			t.Error(err)
		}
	}
	trashed := func() bool {
		return slices.ContainsFunc(h.Did(), func(line string) bool { return strings.HasPrefix(line, "gio trash") })
	}
	sea, err := os.Readlink(link)
	if err != nil {
		t.Fatal(err)
	}
	show(root + dog)
	remove := args{"file": dog}
	if _, err := h.Act("appearance.remove_wallpaper", remove); err == nil || trashed() {
		t.Fatalf("removed while it is shown: %v", err)
	}
	switching = 10 * time.Second
	time.AfterFunc(100*time.Millisecond, func() { show(sea) })
	if _, err := h.Act("appearance.remove_wallpaper", remove); err != nil || !trashed() {
		t.Fatalf("not removed: %v", err)
	}
	if set := h.Did()[0]; !strings.HasSuffix(set, "/1-the-sea.png") {
		t.Errorf("shows something else instead: %s", set)
	}
}

// A path may be typed, where the desktop has no dialog for files.
func TestAFileIsNamedWhole(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for typed, want := range map[string]string{"~/a.png": h.Home("a.png"), "/data/a b.png": "/data/a b.png", "a.png": "", "~": "", "": ""} {
		if file, err := chosen(h, typed); file != want || (err == nil) != (want != "") {
			t.Errorf("%q is %q, %v", typed, file, err)
		}
	}
}

// Of two displays of one model the log, and the bar that asks whether to keep a change, say which.
func TestTwinDisplaysAreToldApart(t *testing.T) {
	root := t.TempDir()
	twin := `"make": "Dell Inc.", "model": "U2720Q", "width": 3840, "height": 2160, "scale": 1.5`
	said := `{"monitors all": [{"name": "eDP-1"}, {"name": "DP-1", ` + twin + `}, {"name": "DP-2", ` + twin + `}]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(said), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	for want, c := range map[string]struct {
		action string
		given  args
	}{
		"Dell U2720Q (DP-2): 1.5× → 2× (on trial)": {"displays.set_scale", args{"display": "DP-2", "scale": "2"}},
		"Dell U2720Q (DP-1):  → 40%":               {"displays.set_brightness", args{"display": "DP-1", "brightness": 40.0}},
		"Built-in display:  → 40%":                 {"displays.set_brightness", args{"display": "eDP-1", "brightness": 40.0}},
		"DP-9:  → 40%":                             {"displays.set_brightness", args{"display": "DP-9", "brightness": 40.0}},
		"Workspace 3:  → Dell U2720Q (DP-2)":       {"workspaces.assign", args{"workspace": "3", "display": "DP-2", "persistent": false}},
	} {
		if does, _, _ := effect(h, c.action, c.given); toldOf(does) != want {
			t.Errorf("%q, not %q", toldOf(does), want)
		}
	}
}

// All that a file or a profile changes is put back at once, and nothing else is changed by that.
func TestSettingsArePutBack(t *testing.T) {
	root := machine(t, "before")
	now := func() map[string]any { return settingsNow(metric.NewHost(root, time.Now())) }
	file := filepath.Join(root, "data", "other.md")
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	text := omafileStart + `{"bar.height": 41, "idle.lock": 1200, "idle.dim": 60}` + omafileEnd
	if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	was := now()
	e := metric.NewEngine(metric.All(), root, nil)
	if done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": true}); err != nil || done.Change != nil || !strings.Contains(done.Said, "bar.height") {
		t.Fatalf("only looking: %v, %v", done, err)
	}
	done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": false})
	if err != nil || done.Said != "3 settings changed." || done.Change["settings"] != "bar.height idle.dim idle.lock" {
		t.Fatalf("%v, %v", done, err)
	}
	// What somebody changes since stays.
	if _, err := e.Set("bar.width", 44.0); err != nil {
		t.Fatal(err)
	}
	was["bar.width"] = 44.0
	if done, err := e.Undo(done.Change["id"].(string)); err != nil || done.Said != "" {
		t.Fatalf("%v, %v", done, err)
	}
	if now := now(); !maps.Equal(now, was) {
		for name := range was {
			if now[name] != was[name] {
				t.Errorf("%s is %v, not %v", name, now[name], was[name])
			}
		}
	}
}
