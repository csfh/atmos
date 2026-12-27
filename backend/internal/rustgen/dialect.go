package rustgen

import (
	"crypto/sha256"
	"fmt"
)

// changes is how often what the two say to each other has changed in a way that nothing below shows, such as what an
// operation takes.
const changes = 5

// dialect is another one whenever a window and an atmosd that were built from different sources would misunderstand each
// other. Each has its own, and atmosd says it as a window connects.
func dialect() string {
	h := sha256.New()
	fmt.Fprintln(h, changes, hubsSource(), shortcutsSource(), viewSource())
	return fmt.Sprintf("%x", h.Sum(nil)[:6])
}

func dialectInRust() string {
	var f file
	f.put("// Generated from backend/internal/rustgen by `just build`. Do not edit.")
	f.put("")
	f.put("/// What this side speaks. An atmosd that says another one as a window connects was built from other sources.")
	f.put("pub const DIALECT: &str = %q;", dialect())
	return f.String()
}

func dialectInGo() string {
	var f file
	f.put("// Code generated from backend/internal/rustgen by `just build`. DO NOT EDIT.")
	f.put("")
	f.put("package protocol")
	f.put("")
	f.put("// Dialect is what this side speaks. A window with another one was built from other sources.")
	f.put("const Dialect = %q", dialect())
	return f.String()
}
