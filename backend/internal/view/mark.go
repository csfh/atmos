package view

// Mark is what a row is known by before its name is read.
type Mark struct {
	// Kind is "app", "device", "wifi", "page", "reach" or "theme". A theme is by its slug, and its colors come with the
	// result that has it, as Colors.
	Kind string `json:"kind"`
	// Of is the file with the icon of an app, the kind of a device, the page, how strong a Wi-Fi network is, or who can
	// reach a program: "open" or "local".
	Of string `json:"of,omitempty"`
}

// App is one of an app, by the file with its icon, which may be empty.
func App(icon string) *Mark { return &Mark{"app", icon} }

// Device is one of a device, by the word for its kind, which may be empty.
func Device(kind string) *Mark { return &Mark{"device", kind} }

// OnPage is one of something that a page has, by the name of that.
func OnPage(slug string) *Mark { return &Mark{"page", slug} }

// Wifi is one of a Wi-Fi network, by how well it is heard: "weak", "fair" or "strong".
func Wifi(strength string) *Mark { return &Mark{"wifi", strength} }

// Reach is one of a program that others can reach, over the network or only on this machine.
func Reach(open bool) *Mark {
	if open {
		return &Mark{"reach", "open"}
	}
	return &Mark{"reach", "local"}
}
