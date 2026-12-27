package metrics

import (
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "hardware.model", Read: hardwareModel})
	Register(Fact{Name: "hardware.form", Read: hardwareForm})
	Register(Fact{Name: "hardware.bios", Read: hardwareBIOS})
	Register(Fact{Name: "hardware.mainboard", Read: func(h *Host) (string, error) {
		name, err := fromMaker(h, "board_vendor", "board_name")
		if err != nil {
			return "", err
		}
		if version, err := dmi(h, "board_version"); err == nil {
			name += " (" + version + ")"
		}
		return name, nil
	}})
	Register(Fact{Name: "drivers.mesa", Read: func(h *Host) (string, error) {
		if version := packageVersion(h, "mesa"); version != "" {
			return version, nil
		}
		return "", Absent("not installed")
	}})
}

func hardwareModel(h *Host) (string, error) { return fromMaker(h, "sys_vendor", "product_name") }

// fromMaker is what something is called, with who made it. Some makers have their name in it already.
func fromMaker(h *Host, vendor, product string) (string, error) {
	name, err := dmi(h, product)
	if err != nil {
		return "", err
	}
	if vendor, err := dmi(h, vendor); err == nil && !strings.HasPrefix(name, vendor) {
		return vendor + " " + name, nil
	}
	return name, nil
}

func hardwareBIOS(h *Host) (string, error) {
	version, err := dmi(h, "bios_version")
	if err != nil {
		return "", err
	}
	if date, err := dmi(h, "bios_date"); err == nil {
		return version + " (" + firmwareDate(date) + ")", nil
	}
	return version, nil
}

// firmwareDate writes the date of a firmware, which is always month/day/year, so that nobody takes
// the month for the day.
func firmwareDate(date string) string {
	for _, layout := range []string{"01/02/2006", "01/02/06"} {
		if t, err := time.Parse(layout, date); err == nil {
			return t.Format(time.DateOnly)
		}
	}
	return date
}

// hardwareForm is what kind of machine it is, by the number that the firmware has for its case.
func hardwareForm(h *Host) (string, error) {
	number, err := dmi(h, "chassis_type")
	if err != nil {
		return "", err
	}
	switch number {
	case "8", "9", "10", "14", "31", "32": // Portable to detachable.
		return "Laptop", nil
	case "3", "5", "6", "7", "17", "23", "28": // Servers, too.
		return "Desktop", nil
	case "4", "15", "16", "35", "36":
		return "Mini PC", nil
	case "13":
		return "All-in-one", nil
	}
	return "", Absent("not reported by the manufacturer")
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
		return "", Absent("not provided by the manufacturer")
	}
	return v, nil
}
