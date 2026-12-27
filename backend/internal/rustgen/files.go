// Package rustgen writes what the window and atmosd both have to know in Rust as well, so that the two can't differ.
package rustgen

// File is one that is generated.
type File struct {
	// Path is where it goes, from the backend directory.
	Path   string
	Source func() string
}

// Files are all of them.
var Files = []File{
	{"../crates/protocol/src/hub.rs", hubsSource},
	{"../crates/protocol/src/shortcut.rs", shortcutsSource},
	{"../crates/protocol/src/view.rs", viewSource},
	{"../crates/protocol/src/dialect.rs", dialectInRust},
	{"internal/protocol/dialect.go", dialectInGo},
}
