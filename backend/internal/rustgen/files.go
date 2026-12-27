package rustgen

// File is one that is generated.
type File struct {
	// Path is where it goes, from the backend directory.
	Path   string
	Source func() string
}

// Files are all of them.
var Files = []File{
	{"../crates/metrics/src/generated.rs", metricsSource},
	{"../crates/metrics/src/hub.rs", hubsSource},
	{"../crates/metrics/src/shortcut.rs", shortcutsSource},
	{"../crates/metrics/src/view.rs", viewSource},
}
