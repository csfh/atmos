package metrics

import (
	"fmt"
	"net"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "network.dns_servers", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			out, err := h.Command("resolvectl", "dns")
			var servers []string
			for l := range strings.Lines(out) {
				list := l // a line that goes on from the one before
				if !strings.HasPrefix(l, " ") {
					_, list, _ = strings.Cut(l, ":")
				}
				for server := range strings.FieldsSeq(list) {
					server, _, _ = strings.Cut(server, "#")
					if net.ParseIP(server) != nil && !slices.Contains(servers, server) {
						servers = append(servers, server)
					}
				}
			}
			if err == nil && len(servers) == 0 {
				err = Lacks("DNS server")
			}
			return strings.Join(servers, ", "), err
		},
	})
	Register(Choice{
		Name: "network.dns", On: Every(5 * time.Second), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			options := []Option{opt("DHCP", "From the network"), opt("Cloudflare", "Cloudflare"), opt("Google", "Google"), opt("AliDNS", "AliDNS")}
			if now, err := line(h, "omarchy-dns"); err != nil {
				return nil, err
			} else if now == "Custom" {
				options = append(options, opt("Custom", "Custom"))
			}
			return options, nil
		},
		Read: func(h *Host) (string, error) { return line(h, "omarchy-dns") },
		Write: func(h *Host, provider string) error {
			_, err := h.Do(Do{Name: "omarchy-dns", Args: []string{provider}, Within: 3 * time.Minute}) // asks for the password itself
			return err
		},
	})
	Register(Choice{
		Name: "network.dns_over_tls", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: always("no", "Off", "opportunistic", "When the server has it", "yes", "Always"),
		Read: func(h *Host) (string, error) {
			out, err := h.Command("resolvectl", "dnsovertls")
			if err != nil {
				return "", err
			}
			for l := range strings.Lines(out) {
				if mode, ok := strings.CutPrefix(strings.TrimSpace(l), "Global:"); ok {
					return strings.TrimSpace(mode), nil
				}
			}
			return "", fmt.Errorf("resolvectl doesn't say whether DNS is encrypted")
		},
		Write: secureNames.write,
	})
}
