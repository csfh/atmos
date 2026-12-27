package rows

import "testing"

// What programs say about themselves reads as if one had written it.
func TestDescriptionsAreWrittenAlike(t *testing.T) {
	for _, c := range []struct{ name, about, want string }{
		{"git", "the fast distributed version control system", "The fast distributed version control system"},
		{"Cursor", "The AI Code Editor.", "The AI Code Editor"},
		{"exfatprogs", "exFAT filesystem utilities", "exFAT filesystem utilities"},
		{"containerd", "containerd container runtime", "containerd container runtime"},
		// Those that say nothing.
		{"Mail", "mail", ""},
		{"Mail", "Mail.", ""},
		{"com.example.player", "player", ""},
		{"Mail", " ", ""},
		// A period that belongs there.
		{"a", "Edits pictures, sounds, etc.", "Edits pictures, sounds, etc."},
		{"a", "Loading...", "Loading..."},
		{"a", "Keeps notes. Finds them again.", "Keeps notes. Finds them again."},
	} {
		if got := described(c.name, c.about); got != c.want {
			t.Errorf("described(%q, %q) = %q, want %q", c.name, c.about, got, c.want)
		}
	}
}
