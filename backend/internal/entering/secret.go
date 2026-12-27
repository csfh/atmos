package entering

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/metrics"
)

// MaySecret is whether a variable of this name may hold a password or a key, which is then not shown as it is typed. atmosd
// never tells the value of one.
func MaySecret(name string) bool {
	name = strings.ToLower(name)
	for _, part := range metrics.SecretWithin {
		if strings.Contains(name, part) {
			return true
		}
	}
	for _, end := range metrics.SecretLast {
		if strings.HasSuffix(name, end) {
			return true
		}
	}
	return false
}

// hidden are the fields whose value is hidden because the name typed beside them says it is a secret: by field name.
// Only a field that is told by the name has one.
func hidden(ask Ask) map[string]bool {
	out := map[string]bool{}
	for _, f := range ask.Dialog.Fields {
		if f.Named {
			out[f.Name] = MaySecret(strings.TrimSpace(ask.Typed["name"]))
		}
	}
	return out
}
