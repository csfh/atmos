package words

// Channel is what a channel of Omarchy's releases is called, and what is in it.
func Channel(id string) (name, about string) {
	switch id {
	case "stable":
		return "Stable", "Tested releases, for everyday use."
	case "rc":
		return "Release candidate", "The next release, while it is being tested."
	case "edge":
		return "Edge", "The newest changes, which can break things."
	case "dev":
		return "Development", "Omarchy's source code, for those who work on it."
	}
	return Titled(id), ""
}
