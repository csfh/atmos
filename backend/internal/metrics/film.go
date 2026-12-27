package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(hyprChoice("film.auto_hdr", "render.cm_auto_hdr", "0", "Off", "1", "On", "2", "On, with the display's own colors"))
	// It has made displays go dark for seconds each time that a program fills the screen.
	scanout := hyprChoice("film.direct_scanout", "render.direct_scanout", "0", "Off", "2", "For games", "1", "On")
	scanout.Trial = true
	Register(scanout)
}
