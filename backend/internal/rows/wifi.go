package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Wifi are the Wi-Fi networks that can be heard. Connect asks no password of a saved one, which nothing else would
// explain.
func Wifi(m machine.Machine) []view.Entry {
	return each(m, "network.wifi_networks", wifiNetwork)
}

func wifiNetwork(r metric.Row) view.Entry {
	name := r.Text("name")
	strength := strengthOf(r.Number("signal"))
	connected, saved := r.Flag("connected"), r.Flag("saved")
	state := ""
	switch {
	case connected:
		state = "Connected"
	case saved:
		state = "Saved"
	}
	secured := "Open to anyone"
	if r.Flag("secure") {
		secured = "Secured"
	}
	e := view.Entry{
		Key: name, Title: name, Mark: view.Wifi(strength),
		Detail: view.Details(state, words.Raised(strength), secured),
	}
	if connected {
		e.Buttons = []view.Button{press("Disconnect", view.Run("network.wifi_leave", nil))}
		// With it a phone joins without anybody typing the password.
		e.Asides = []view.Button{press("Show QR code", view.Run("network.wifi_share", nil))}
	} else {
		join := view.Run("network.wifi_join", view.Args{"name": name}, name)
		if r.Flag("secure") && !saved {
			connect := asked("Connect", "Enter the password of this network.", join,
				view.Field{Name: "password", Label: "Password", Secret: true})
			connect.Asks.Title = fmt.Sprintf("Connect to %s", name)
			e.Buttons = []view.Button{connect}
		} else {
			e.Buttons = []view.Button{press("Connect", join)}
		}
	}
	if saved {
		e.Asides = append(e.Asides, confirmed("Forget", "You will need the password to connect to this network again.",
			view.Run("network.wifi_forget", view.Args{"name": name}, name)))
	}
	return e
}

// strengthOf is how well a network is heard, from its signal in percent.
func strengthOf(percent float64) string {
	switch {
	case percent >= 70:
		return "strong"
	case percent >= 40:
		return "fair"
	}
	return "weak"
}
