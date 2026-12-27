package search

import (
	"slices"
	"testing"
)

func TestWhatIsAskedToBeDoneLeadsToTheSetting(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"change password", "accounts", "Password"},
		{"change theme", "appearance", "Theme"},
		{"set wallpaper", "appearance", "Wallpaper"},
		{"background intros", "appearance", "Play intro videos"},
		{"animated wallpaper", "appearance", "Play intro videos"},
		{"change resolution", "displays", "Resolution"},
		{"disable firewall", "security", "Firewall"},
		{"turn off animations", "windows", "Animations"},
		{"auto lock", "idle", "Lock the screen after"},
		{"bigger cursor", "accessibility", "Cursor size"},
		{"screen saver", "idle", "Screensaver"},
		{"take screenshot", "capture", "Capture"},
		{"print screen", "capture", "Capture"},
		{"dual monitor", "displays", "Displays"},
		{"app store", "software", "Software"},
		{"free memory", "monitor", "Memory in use"},
		{"two finger scroll", "input", "Scroll distance on the touchpad"},
		{"accent letters", "input", "Caps Lock key"},
		{"mouse battery", "bluetooth", "Paired devices"},
		{"port in use", "sentinel", "Open ports"},
		{"run command on theme change", "hooks", "Add a script"},
		{"redshift", "displays", "Night light"},
		{"beta", "system", "Update channel"},
		{"model", "hardware", "Hardware"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	// The setting that is called all of it comes before the others beside it.
	settingOf := func(query string) string {
		for _, f := range lookFor(query) {
			if f.hasKey {
				return f.label
			}
		}
		return ""
	}
	if got := settingOf("window border"); got != "Border" {
		t.Errorf("window border is %q", got)
	}
	if got := settingOf("bar position"); got != "Position" {
		t.Errorf("bar position is %q", got)
	}
	// "Add" alone leads nowhere, and is no address.
	if found := lookFor("add printer"); len(found) != 0 {
		t.Errorf("add printer finds %v", found)
	}
}

func TestAQuestionLeadsToItsAnswer(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"what is my ip", "network", "IP address"},
		{"why does my screen turn off", "idle", "Lock the screen after"},
		{"why is my fan so loud", "monitor", "Fans"},
		{"how much ram", "monitor", "Memory in use"},
		{"is my firewall on", "security", "Firewall"},
		{"my mic is muted", "sound", "Mute microphone"},
		{"how do I change my wallpaper", "appearance", "Wallpaper"},
		{"everything is tiny", "appearance", "Text size"},
		{"light theme", "appearance", "Theme"},
		{"dark theme", "appearance", "Theme"},
		{"dark", "appearance", "Dark mode"},
		{"dark mode", "appearance", "Dark mode"},
		// Not the button that does the opposite.
		{"never sleep", "idle", "Stay awake"},
		{"don't sleep", "idle", "Stay awake"},
		{"slow mouse", "input", "Pointer speed"},
		{"mouse wheel too fast", "input", "Scroll distance"},
		{"overheating", "monitor", "Temperatures"},
		{"daylight saving", "system", "Time zone"},
		{"restore settings", "omafile", "Load settings from a file"},
		{"internet slow", "network", "Speed test"},
		{"screen upside down", "displays", "Rotation"},
		{"lock now", "power", "Lock"},
		{"remove program", "applications", "Installed apps"},
		// What is wrong, for who doesn't know what it comes from.
		{"screen won't lock", "idle", "Stay awake"},
		{"computer won't sleep", "idle", "Stay awake"},
		{"nobody can hear me", "sound", "Mute microphone"},
		{"can't hear anything", "sound", "Test the sound"},
		{"notifications not showing", "notifications", "Do Not Disturb"},
		{"yellow screen", "displays", "Night light"},
		{"screen tearing", "displays", "Refresh rate"},
		{"blurry", "displays", "Scale"},
		{"bar missing", "bar", "Show the bar"},
		{"dock missing", "bar", "Show the dock"},
		{"wrong keyboard", "input", "Keyboard layout"},
		{"scrolling backwards", "input", "Natural scrolling"},
		{"app opens by itself", "applications", "Startup apps"},
		{"app won't close", "monitor", "Busiest programs"},
		{"recording no sound", "capture", "Recording sound"},
		{"headphones won't connect", "bluetooth", "Bluetooth"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	list := lookFor("dark themes")
	if !slices.ContainsFunc(list, func(f found) bool { return f.hasKey && f.key == "draw themes" }) {
		t.Errorf("dark themes does not find the themes: %v", list)
	}
}

func TestSearchKnowsWhatPeopleAskFor(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"slow", "sentinel", "Busiest programs"},
		{"rebind", "keybindings", "Keybindings"},
		{"first day of the week", "bar", "First day of the week"},
		{"week starts", "system", "Date and number format"},
		{"sync settings", "omafile", "Save settings to a file"},
		{"tray icons", "bar", "Widgets on the bar"},
		{"multitasking", "workspaces", "Workspaces"},
		{"floating", "windows", "Tiling layout"},
		{"dock", "bar", "Show the dock"},
		{"clock", "bar", "Clock format"},
		{"24-hour", "bar", "Clock format"},
		{"plugins", "bar", "Bar"},
		{"widgets", "bar", "Widgets on the bar"},
		{"tui", "applications", "Add a terminal app"},
		{"pin app", "bar", "Apps in the dock"},
		{"currency", "system", "Date and number format"},
		{"paper size", "system", "Date and number format"},
		{"metric", "system", "Date and number format"},
		{"a4", "system", "Date and number format"},
		{"decimal comma", "system", "Date and number format"},
		{"week starts", "system", "Date and number format"},
		{"ultrawide", "windows", "Keep a single window square"},
		{"window ratio", "windows", "Keep a single window square"},
		{"mac address", "network", "Network adapters"},
		{"problems", "sentinel", "Needs attention"},
		{"crash", "sentinel", "Needs attention"},
		{"health", "sentinel", "Needs attention"},
		{"about", "hardware", "Hardware"},
		{"jpg", "capture", "Screenshot format"},
		{"webm", "capture", "Recording format"},
		{"test speakers", "sound", "Test the sound"},
		{"no sound", "sound", "Test the sound"},
		{"sound not working", "sound", "Restart audio"},
		{"pipewire", "sound", "Restart audio"},
		{"restart shell", "bar", "Restart the bar and dock"},
		{"bar frozen", "bar", "Restart the bar and dock"},
		{"bar missing", "bar", "Restart the bar and dock"},
		{"restart", "power", "Restart"},
		{"mic test", "sound", "Test the microphone"},
		{"factory reset", "changes", "Undo all changes"},
		{"undo", "changes", "Undo all changes"},
		{"bar bottom", "bar", "Position"},
		{"screen brightness", "displays", "Brightness"},
		{"brightness", "displays", "Brightness"},
		{"resolution", "displays", "Resolution"},
		{"refresh rate", "displays", "Refresh rate"},
		{"display scaling", "displays", "Scale"},
		{"rotate screen", "displays", "Rotation"},
		{"scroll speed", "input", "Scroll distance"},
		{"typing speed", "input", "Repeat rate"},
		{"right click", "input", "Left-handed mouse"},
		{"louder", "sound", "Volume"},
		{"quiet", "sound", "Volume"},
		{"border width", "windows", "Border"},
		{"folder", "capture", "Save screenshots in"},
		{"remove app", "applications", "Installed apps"},
		{"disable animations", "windows", "Animations"},
		{"can't hear anything", "sound", "Test the sound"},
		{"running programs", "sentinel", "Busiest programs"},
		{"update notifications", "system", "Notify me about updates"},
		{"battery life", "power", "Power profile"},
	} {
		expectFound(t, c.query, c.page, c.label)
	}
}

func TestSearchPutsWhatPeopleAskForFirst(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"ai", "agentic", "Agentic"},
		{"virtual desktops", "workspaces", "Workspaces"},
		{"passkey", "security", "Security key"},
		{"proxy", "environment", "Environment variables"},
		{"open with", "defaults", "Defaults"},
		{"multiple monitors", "displays", "Displays"},
		{"turn off screen", "idle", "Lock the screen after"},
		{"turn off", "power", "Shut down"},
		{"apps", "applications", "Applications"},
		{"default apps", "defaults", "Defaults"},
		{"144hz", "displays", "Refresh rate"},
		{"root", "security", "Skip password prompts"},
		// What says nothing about what is looked for.
		{"theme settings", "appearance", "Theme"},
		{"wifi settings", "network", "Network"},
		{"window manager", "windows", "Windows"},
		{"network manager", "network", "Network"},
		{"package manager", "software", "Software"},
		{"task manager", "monitor", "Busiest programs"},
		{"set default apps", "defaults", "Defaults"},
		{"crash report", "tweaks", "Notify me about crashes"},
		{"core dump", "tweaks", "Notify me about crashes"},
		{"inotify", "tweaks", "File watch limit"},
		{"open links", "defaults", "Browser"},
		{"screen flicker", "displays", "Refresh rate"},
		{"charge to 80", "power", "Limit charging"},
		{"clean up", "disks", "Disk usage"},
		{"copy settings to new laptop", "omafile", "Save settings to a file"},
		{"hdmi sound", "sound", "Output device"},
		{"sunset", "displays", "Night light"},
		{"presentation mode", "idle", "Stay awake"},
		{"what did i change", "changes", "Changes"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	// The apps first, and not what the kernel's defaults are.
	def := lookFor("default")
	for _, f := range def[:min(5, len(def))] {
		if f.page != "defaults" {
			t.Errorf("default finds %s first: %v", f.page, def)
		}
	}
	for _, f := range def {
		if f.page == "tweaks" {
			t.Errorf("default finds the kernel's defaults: %v", def)
		}
	}
	// Four letters in the middle of a word are chance.
	if len(lookFor("lid")) != 0 || len(lookFor("ping")) != 0 {
		t.Error("lid or ping finds something")
	}
	labels := labelsOf
	if !slices.Equal(labels("sound settings"), labels("sound")) {
		t.Errorf("sound settings is %v, sound is %v", labels("sound settings"), labels("sound"))
	}
	if !slices.Contains(labels("save settings"), "Save settings to a file") {
		t.Errorf("save settings is %v", labels("save settings"))
	}
	// The page about the machine, not the first setting that tells about something.
	expectFirst(t, "about", "hardware", "Hardware")
}

// Of several that a word finds alike, the one that is mostly called so comes first.
func TestWhatAWordMostlyMeansComesFirst(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"time", "system", "System"},
		{"timer", "notifications", "Add a reminder"},
		{"set a timer", "notifications", "Add a reminder"},
		{"version", "system", "Omarchy version"},
		{"reset", "changes", "Reset"},
		{"encrypted", "security", "System drive encryption"},
		{"transparent", "windows", "Window transparency"},
		{"speakers", "sound", "Sound"},
		{"backup", "system", "Create a snapshot"},
		{"loud", "sound", "Volume"},
		{"laptop gets hot", "monitor", "Monitor"},
		{"change my name", "accounts", "Full name"},
		{"change user name", "accounts", "Username"},
		{"password too often", "security", "Skip password prompts"},
		{"device manager", "hardware", "Hardware"},
		{"which programs are listening", "sentinel", "Open ports"},
		{"changelog", "system", "Update channel"},
		{"padding", "windows", "Inner gaps"},
		{"macro", "keybindings", "Add a shortcut"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	labels := labelsOf
	if got := labels("time"); len(got) < 2 || got[0] != "System" || got[1] != "Time zone" {
		t.Errorf("time is %v", got[:min(2, len(got))])
	}
	// Two words in a row are one, but not where that begins another word by chance.
	if slices.Contains(labels("timer"), "Time remaining") {
		t.Error("timer finds time remaining")
	}
	if got := labels("paste"); !slices.Equal(got, []string{"Paste with the middle button", "Clipboard history"}) {
		t.Errorf("paste is %v", got)
	}
	if got := labels("darkmode"); len(got) == 0 || got[0] != "Dark mode" {
		t.Errorf("darkmode is %v", got)
	}
	// "Gets" says nothing.
	if !slices.Equal(labels("laptop gets hot"), labels("hot")) {
		t.Errorf("laptop gets hot is %v, hot is %v", labels("laptop gets hot"), labels("hot"))
	}
}

// The key is chosen in one place, and what it types is listed in another.
func TestBothHalvesOfTheComposeKeyAreFound(t *testing.T) {
	for _, query := range []string{"compose key", "euro sign", "umlauts", "accents", "special characters"} {
		labels := labelsOf(query)
		if !slices.Contains(labels, "Caps Lock key") || !slices.Contains(labels, "Compose sequences") {
			t.Errorf("%s: %v", query, labels)
		}
	}
}

func TestSearchUnderstandsWholePhrases(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"disk full", "disks", "Disks"},
		{"battery saver", "power", "Power profile"},
		{"what is using memory", "monitor", "Busiest programs"},
		{"microphone not working", "sound", "Microphone volume"},
		{"mouse too fast", "input", "Pointer speed"},
		{"keep screen on", "idle", "Stay awake"},
		{"stop screen from turning off", "idle", "Stay awake"},
		{"screen turns off", "idle", "Lock the screen after"},
		{"change my password", "accounts", "Password"},
		{"change time", "system", "Time zone"},
		{"log off", "power", "Log out"},
		{"move the bar", "bar", "Position"},
		{"remove a widget", "bar", "Widgets on the bar"},
		{"reorder the dock", "bar", "Apps in the dock"},
		{"remove the theme", "appearance", "Theme"},
		{"delete wallpaper", "appearance", "Wallpaper"},
		{"delete script", "hooks", "Hook scripts"},
		{"delete shortcut", "keybindings", "Desktop shortcuts"},
		{"delete profile", "profiles", "Saved profiles"},
		{"cancel reminder", "notifications", "Reminders"},
		{"forget wifi", "network", "Wi-Fi"},
		{"show qr code", "network", "Wi-Fi"},
		{"share wifi", "network", "Wi-Fi"},
		{"disconnect vpn", "network", "VPN"},
		{"unpair", "bluetooth", "Paired devices"},
		{"edit variable", "environment", "Environment variables"},
		{"disable startup app", "applications", "Startup apps"},
		{"pin app", "bar", "Apps in the dock"},
		{"pin page", "favorites", "Favorites"},
		{"check for updates", "software", "Check for updates"},
		{"refresh updates", "software", "Check for updates"},
		{"force quit", "monitor", "Busiest programs"},
		{"take a snapshot", "system", "Create a snapshot"},
		{"updates", "software", "Updates"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
}

func TestSearchKnowsWhatPeopleCallThings(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"wifi", "network", "Network"},
		{"timezone", "system", "Time zone"},
		{"cpu", "monitor", "Processor usage"},
		{"load average", "monitor", "System load"},
		{"font size", "appearance", "Text size"},
		{"shortcuts", "keybindings", "Keybindings"},
		{"default browser", "defaults", "Browser"},
		{"accent", "appearance", "Accent color"},
		{"background", "appearance", "Appearance"},
		{"help", "diagnostics", "Diagnostics"},
		{"projector", "displays", "Displays"},
		{"flatpak", "software", "Software"},
		{"gtk", "appearance", "Accent color"},
		{"compose", "input", "Compose sequences"},
		{"ctrl", "input", "Caps Lock key"},
		{"tailscale", "network", "VPN"},
		{"currency", "system", "Date and number format"},
		{"language", "system", "Language"},
		{"disk speed test", "disks", "Drive speed test"},
		{"benchmark", "disks", "Drive speed test"},
		{"speed test", "network", "Speed test"},
		{"rollback", "system", "Restore a snapshot"},
		{"snapshot", "system", "Create a snapshot"},
		{"2fa", "security", "Security key"},
		{"sensitivity", "input", "Pointer speed"},
		{"trackpad speed", "input", "Scroll distance on the touchpad"},
		{"user picture", "accounts", "Picture"},
		{"new password", "accounts", "Password"},
		{"stop program", "monitor", "Busiest programs"},
		{"delete app", "applications", "Installed apps"},
		{"disk usage", "disks", "Disk usage"},
		{"free up space", "disks", "Disk usage"},
		{"what takes up space", "disks", "Disk usage"},
		{"biggest files", "disks", "Disk usage"},
		{"smart", "disks", "Drives"},
		{"color scheme", "appearance", "Theme"},
		{"icon theme", "appearance", "App icons"},
		{"bar transparent", "bar", "Background"},
		{"save location", "capture", "Save screenshots in"},
		{"touch id", "security", "Fingerprint"},
		{"uninstall", "applications", "Applications"},
		{"sshd", "security", "SSH server"},
		{"remote login", "security", "SSH server"},
		{"sign in remotely", "security", "SSH sign-in command"},
		{"ssh command", "security", "SSH sign-in command"},
		{"ssh keys", "security", "SSH sign-in method"},
		{"authorized_keys", "security", "SSH sign-in method"},
		{"rename", "system", "Hostname"},
		{"move to new computer", "omafile", "Save settings to a file"},
		{"alerts", "notifications", "Notifications"},
		// The page and what is on it.
		{"sound volume", "sound", "Sound"},
		{"input speed", "input", "Pointer speed"},
		// A slip of the finger.
		{"voluem", "sound", "Sound"},
		{"blutooth", "bluetooth", "Bluetooth"},
		{"brigtness", "displays", "Displays"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	// What is for touchpads is so by either name.
	trackpad, touchpad := labelSet("trackpad"), labelSet("touchpad")
	for label := range touchpad {
		if !trackpad[label] {
			t.Errorf("trackpad does not find %s, which touchpad does", label)
		}
	}
	// One word with a sign in it, and two words with one between them.
	labels := labelsOf
	if !slices.Equal(labels("wi-fi"), labels("wifi")) {
		t.Errorf("wi-fi is %v, wifi is %v", labels("wi-fi"), labels("wifi"))
	}
	if slices.Contains(labels("wi-fi"), "Update firmware") {
		t.Error("wi-fi finds update firmware")
	}
	// Also in two, and before all of it is there.
	if !slices.Equal(labels("wi fi"), labels("wifi")) {
		t.Errorf("wi fi is %v, wifi is %v", labels("wi fi"), labels("wifi"))
	}
	if !slices.Equal(labels("wi f"), labels("wif")) {
		t.Errorf("wi f is %v, wif is %v", labels("wi f"), labels("wif"))
	}
	if !slices.Equal(labels("wi fi network"), labels("wifi network")) {
		t.Errorf("wi fi network is %v, wifi network is %v", labels("wi fi network"), labels("wifi network"))
	}
	if got := joinedWords("do not set up a pc"); !slices.Equal(got, []string{"donot", "setup", "a", "pc"}) {
		t.Errorf("joined words are %v", got)
	}
	expectFirst(t, "do not disturb", "notifications", "Notifications")
	expectFirst(t, "sound/volume", "sound", "Sound")
	if !slices.Contains(labels("night & light"), "Night light") {
		t.Errorf("night & light is %v", labels("night & light"))
	}
	// Not everything on a page for its name, nor the middle of a word while a start fits.
	if len(lookFor("sound")) >= 10 || len(lookFor("printer")) != 0 {
		t.Error("sound finds ten or more, or printer finds something")
	}
	for _, f := range lookFor("ai") {
		if f.label == "Mainboard" {
			t.Error("ai finds the mainboard")
		}
	}
}

func TestSystemdIsNotASystemDrive(t *testing.T) {
	var names []string
	for _, f := range lookFor("systemd") {
		names = append(names, f.name())
	}
	if !slices.Equal(names, []string{"Services"}) {
		t.Errorf("systemd finds %v", names)
	}
	if !slices.ContainsFunc(lookFor("system drive"), func(f found) bool { return f.label == "System drive encryption" }) {
		t.Error("system drive does not find system drive encryption")
	}
}

func TestEverydayWordsLeadToWhatTheyMean(t *testing.T) {
	for _, c := range []struct {
		query, page, key string
	}{
		{"wireless", "network", ""},
		{"panel", "bar", ""},
		{"video", "capture", ""},
		{"airpods", "bluetooth", ""},
		{"partitions", "disks", ""},
		{"orientation", "displays", ""},
		{"upgrade", "software", ""},
		{"update", "software", ""},
		{"uptime", "system", "system.uptime"},
		{"bandwidth", "monitor", "chart network.received"},
		{"gestures", "workspaces", "workspaces.swipe"},
		{"earphones", "sound", "audio.output"},
		{"volume mixer", "sound", "list audio.programs"},
		{"app volume", "sound", "list audio.programs"},
		{"hibernate", "power", "power.hibernate"},
		{"sleep", "power", "power.suspend"},
		{"reboot to bios", "power", "power.firmware"},
		{"reboot", "power", "power.restart"},
		{"listening ports", "sentinel", "list network.listening"},
	} {
		list := lookFor(c.query)
		ok := len(list) > 0 && list[0].page == c.page && (c.key == "" || list[0].hasKey && list[0].key == c.key)
		if !ok {
			t.Errorf("%s: first is not %s %s", c.query, c.page, c.key)
		}
	}
}

func TestWhatOnlyAsksForThePasswordIsNotAboutIt(t *testing.T) {
	// SSH is set up to do without, which the next one tells of, and the last two are there to use instead.
	about := []string{
		"Password",
		"Skip password prompts",
		"Docker without a password",
		"Start without a password",
		"Connect to another network",
		"Set up SSH",
		"SSH sign-in method",
		"Fingerprint",
		"Security key",
		"Accounts",
	}
	if got := labelsOf("password"); !slices.Equal(got, about) {
		t.Errorf("password finds %v", got)
	}
	terminal := labelsOf("terminal")
	if !slices.Contains(terminal, "Terminal") || slices.Contains(terminal, "Update firmware") {
		t.Errorf("terminal finds %v", terminal)
	}
	// What else a hint says still counts.
	if !slices.Contains(labelsOf("website addresses"), "DNS provider") {
		t.Error("website addresses does not find the DNS provider")
	}
}

// labelSet is the labels of what the search finds for a query.
func labelSet(query string) map[string]bool {
	set := map[string]bool{}
	for _, label := range labelsOf(query) {
		set[label] = true
	}
	return set
}

// joinedWords is the words of a query with the short ones together, as the search joins them.
func joinedWords(query string) []string { return joined(plain(query)) }
