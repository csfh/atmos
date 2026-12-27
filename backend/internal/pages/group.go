package pages

// Group is a cluster of pages in the sidebar, by its title there.
type Group string

const (
	Overview Group = "Overview"
	Desktop  Group = "Desktop"
	Input    Group = "Input"
	Devices  Group = "Devices"
	Apps     Group = "Apps"
	Admin    Group = "Admin"
)
