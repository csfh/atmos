package metrics

import "regexp"

var (
	packageName = regexp.MustCompile(`^[a-z0-9@_+][a-z0-9@._+-]*$`)
	sizeText    = regexp.MustCompile(`^([\d.]+) (B|KiB|MiB|GiB)$`)
)
