package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var networkPage = Page{
	Slug: "network", Group: Devices, Label: "Network",
	About: "Wi-Fi, addresses, DNS, and VPN.",
	Sections: []Section{
		{"Wi-Fi", []Item{
			set("network.wifi", "Wi-Fi", ""),
			run("network.wifi_scan", "Scan for networks", "Refreshes the list of nearby networks.", "Scan"),
			list(rows.Wifi, "No networks nearby", "network.wifi_networks"),
			run("network.wifi_join", "Connect to another network", "Use this for a network that hides its name.", "Connect").fields(field("name", "Name"), field("password", "Password").secret().optional()),
		}},
		{"Network connection", []Item{
			set("network.connection", "Connection type", ""),
			set("network.link", "Cable speed", ""),
			set("network.address", "IP address", ""),
			set("network.gateway", "Router address", ""),
			set("network.received", "Download speed", ""),
			set("network.sent", "Upload speed", ""),
		}},
		{"DNS", []Item{
			set("network.dns", "DNS provider", "Looks up website addresses. Asks for your password."),
			set("network.dns_servers", "DNS servers", ""),
			set("network.dns_over_tls", "Encrypt DNS", "Hides which websites you look up. Asks for your password."),
		}},
		{"Connection settings", []Item{
			list(rows.Connections, "Not connected to a network", "network.controls"),
		}},
		{"VPN", []Item{
			list(rows.Vpns, "No VPN is set up", "network.vpns").switches("Name", "Connected"),
		}},
		{"Internet speed", []Item{
			run("network.speed_test", "Speed test", "Measures your download and upload speed.", "Start"),
		}},
		{"Network adapters", []Item{
			list(rows.Interfaces, "No network adapters", "network.interfaces"),
		}},
		{"Related", []Item{
			link("bluetooth"),
			link("security"),
		}},
	},
}
