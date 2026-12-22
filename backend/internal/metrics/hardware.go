package metrics

import (
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "hardware.model", Read: hardwareModel})
	Register(Fact{Name: "hardware.bios", Read: hardwareBIOS})
}

func hardwareModel(h *Host) (string, error) {
	product, err := dmi(h, "product_name")
	if err != nil {
		return "", err
	}
	// Some makers repeat their name in the product.
	if vendor, err := dmi(h, "sys_vendor"); err == nil && !strings.HasPrefix(product, vendor) {
		return vendor + " " + product, nil
	}
	return product, nil
}

func hardwareBIOS(h *Host) (string, error) {
	version, err := dmi(h, "bios_version")
	if err != nil {
		return "", err
	}
	if date, err := dmi(h, "bios_date"); err == nil {
		return version + " (" + date + ")", nil
	}
	return version, nil
}

// dmi reads what the maker wrote into the firmware, unless they left the placeholder.
func dmi(h *Host, name string) (string, error) {
	b, err := h.File("/sys/class/dmi/id/" + name)
	if err != nil {
		return "", err
	}
	v := strings.TrimSpace(string(b))
	switch strings.ToLower(v) {
	case "", "default string", "to be filled by o.e.m.", "system product name", "system manufacturer":
		return "", Absent("the maker did not fill this in")
	}
	return v, nil
}
