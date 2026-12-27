package rows

import "github.com/csfh/atmos/backend/internal/view"

// asVersion is a row whose value is a version of its own.
func asVersion(e view.Entry, version string) view.Entry {
	e.Value, e.Version = version, true
	return e
}

// asUpdate is a row whose value goes from one version to another, and says which part of the new one is new.
func asUpdate(e view.Entry, was, now string) view.Entry {
	e.Value, e.Version, e.Newer = was+view.Arrow+now, true, newer(was, now)
	return e
}
