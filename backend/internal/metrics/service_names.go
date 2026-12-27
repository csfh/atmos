package metrics

import (
	"strconv"
	"strings"
)

// serviceAbout is what a service says about itself besides its name. For some that is all they say, and others begin
// with it: `[limine-snapper-sync.service] automatically synchronizes`.
func serviceAbout(name, about string) string {
	bare := func(text string) string { return strings.TrimSuffix(text, ".service") }
	if bare(about) == bare(name) {
		return ""
	}
	if own, rest, found := strings.Cut(about, "]"); found && bare(strings.TrimPrefix(own, "[")) == bare(name) {
		return strings.TrimLeft(rest, ":- ")
	}
	return about
}

// serviceTitle is the name of a service without what systemd adds to it: `app-print\x2dapplet@autostart.service` is
// `print-applet`, `app-com.mitchellh.ghostty.service` is `com.mitchellh.ghostty`, and with the numbers that it was
// started for, `dbus-:1.39-org.a11y.atspi.Registry@0.service` is `org.a11y.atspi.Registry`.
func serviceTitle(name string) string {
	name = strings.TrimSuffix(name, ".service")
	if on := onBus.FindStringSubmatch(name); on != nil {
		return on[1]
	}
	if app, starts := strings.CutSuffix(name, "@autostart"); starts {
		name = strings.TrimPrefix(app, "app-")
	} else if app, ok := strings.CutPrefix(name, "app-"); ok && strings.Contains(app, ".") {
		// An app's own name for itself has dots, and what else begins so may just be called that.
		name = app
	}
	return unescaped(name)
}

// unescaped is the name of a unit with the characters that systemd writes in another way.
func unescaped(name string) string {
	return escaped.ReplaceAllStringFunc(name, func(code string) string {
		n, _ := strconv.ParseUint(code[2:], 16, 8)
		return string(rune(n))
	})
}
