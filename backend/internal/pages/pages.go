// Package pages is what each page of Atmos holds: its settings, buttons and lists, in the words that people read. A
// setting is written down in one place, which the window, the command line and agents all show it from.
//
// How a setting is shown follows from the kind of its metric: a toggle is a switch, a level a slider, a choice a menu.
// The rows of lists are made in package rows.
package pages

// All are the pages, in the order of the sidebar.
var All []Page

// Some lists tell of all pages, so these are only known once those are.
func init() {
	All = []Page{
		homePage,
		monitorPage,
		sentinelPage,
		favoritesPage,
		appearancePage,
		displaysPage,
		windowsPage,
		workspacesPage,
		barPage,
		notificationsPage,
		profilesPage,
		inputPage,
		keybindingsPage,
		accessibilityPage,
		soundPage,
		filmPage,
		cameraPage,
		capturePage,
		hardwarePage,
		graphicsPage,
		driversPage,
		disksPage,
		networkPage,
		bluetoothPage,
		powerPage,
		idlePage,
		defaultsPage,
		agenticPage,
		applicationsPage,
		softwarePage,
		hooksPage,
		environmentPage,
		systemPage,
		tweaksPage,
		omafilePage,
		accountsPage,
		securityPage,
		servicesPage,
		diagnosticsPage,
		changesPage,
	}
}
