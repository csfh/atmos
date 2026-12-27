package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/view"
)

// Mends are what can be done about a service that failed: see what it said last, and start it again. Starting is
// asked about first where it does more than anybody would think, and so it is if starting says what that is.
func Mends(user bool, name, title, starting string) []view.Button {
	call := func(action string) view.Call {
		return view.Run(action, view.Args{"name": name, "user": user}, serviceOn(name, user)...)
	}
	log := press("Log", call("services.log"))
	start := press("Start", call("services.start"))
	if starting != "" {
		start = confirmed("Start", starting, call("services.start"))
		start.Asks.Title = fmt.Sprintf("Start the system service %s?", title)
	}
	return []view.Button{log, start}
}
