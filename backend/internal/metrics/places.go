package metrics

import (
	"cmp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// countryNames has the usual names of countries that the tables turn around.
var countryNames = map[string]string{
	"Britain (UK)": "United Kingdom", "Korea (South)": "South Korea", "Korea (North)": "North Korea",
}

// countryAlso is what else people call a country, for a search to find it by.
var countryAlso = map[string]string{
	"AE": "UAE, Emirates", "CZ": "Czechia", "DE": "Deutschland", "ES": "España",
	"GB": "UK, Great Britain, British, England, Scotland, Wales, Northern Ireland", "NL": "Holland",
	"TR": "Türkiye", "US": "USA, US, America, American",
}

// layoutAlso is the same for keyboard layouts: what their first keys spell, and the countries of one that has many.
var layoutAlso = map[string]string{
	"at": "QWERTZ", "be": "AZERTY", "ch": "QWERTZ, Swiss", "de": "QWERTZ", "fr": "AZERTY",
	"latam": "Latin America, Mexico, Argentina, Chile, Colombia, Peru, Venezuela", "us": "QWERTY",
}

// placesAlso has large cities without a time zone of their own, and what the clock of a zone is called.
var placesAlso = map[string]string{
	"Africa/Cairo":                   "Alexandria",
	"Africa/Casablanca":              "Rabat, Marrakesh",
	"Africa/Johannesburg":            "Cape Town, Pretoria, Durban, SAST",
	"Africa/Lagos":                   "Abuja",
	"America/Argentina/Buenos_Aires": "Rosario",
	"America/Bogota":                 "Medellin, Cali",
	"America/Chicago":                "Texas, Houston, Dallas, Austin, San Antonio, Minneapolis, New Orleans, Nashville, Milwaukee, Illinois, Minnesota, Wisconsin, Louisiana, Tennessee, Missouri, CST, CDT",
	"America/Denver":                 "Colorado, Utah, Salt Lake City, New Mexico, Albuquerque, MST, MDT",
	"America/Edmonton":               "Calgary, Alberta",
	"America/Los_Angeles":            "California, San Francisco, San Diego, San Jose, Seattle, Washington State, Portland, Oregon, Las Vegas, Nevada, PST, PDT",
	"America/Mexico_City":            "Guadalajara, Puebla",
	"America/New_York":               "NYC, Washington DC, Boston, Massachusetts, Philadelphia, Pennsylvania, Miami, Orlando, Florida, Atlanta, Georgia, Baltimore, Ohio, Cleveland, Virginia, Carolina, Charlotte, New Jersey, EST, EDT",
	"America/Phoenix":                "Arizona, Tucson",
	"America/Sao_Paulo":              "Rio de Janeiro, Brasilia",
	"America/Toronto":                "Ottawa, Ontario, Quebec, Montreal",
	"America/Vancouver":              "British Columbia, Victoria",
	"Asia/Dhaka":                     "Chittagong",
	"Asia/Dubai":                     "Abu Dhabi",
	"Asia/Ho_Chi_Minh":               "Hanoi, Da Nang",
	"Asia/Jakarta":                   "Bandung",
	"Asia/Karachi":                   "Islamabad, Lahore",
	"Asia/Kolkata":                   "Mumbai, Bombay, Delhi, Bangalore, Bengaluru, Chennai, Hyderabad, Pune, IST",
	"Asia/Riyadh":                    "Jeddah, Mecca",
	"Asia/Shanghai":                  "Beijing, Shenzhen, Guangzhou, Chengdu",
	"Asia/Tokyo":                     "Osaka, Kyoto, Yokohama, Nagoya, Sapporo, JST",
	"Asia/Seoul":                     "Busan, KST",
	"Australia/Brisbane":             "Gold Coast, Queensland",
	"Australia/Sydney":               "Canberra, AEST, AEDT",
	"Europe/Amsterdam":               "Rotterdam, The Hague, Utrecht, CET, CEST",
	"Europe/Athens":                  "Thessaloniki",
	"Europe/Berlin":                  "Munich, Hamburg, Frankfurt, Cologne, Stuttgart, Düsseldorf, Leipzig, CET, CEST",
	"Europe/Brussels":                "Antwerp, Ghent, CET, CEST",
	"Europe/Budapest":                "CET, CEST",
	"Europe/Copenhagen":              "Aarhus, Odense, CET, CEST",
	"Europe/Dublin":                  "Cork, Galway",
	"Europe/Istanbul":                "Ankara, Izmir",
	"Europe/Kyiv":                    "Lviv, Odesa, Kharkiv",
	"Europe/Lisbon":                  "Porto",
	"Europe/London":                  "Manchester, Birmingham, Edinburgh, Glasgow, Liverpool, Cardiff, Belfast, GMT, BST",
	"Europe/Madrid":                  "Barcelona, Valencia, Seville, CET, CEST",
	"Europe/Moscow":                  "Saint Petersburg, MSK",
	"Europe/Oslo":                    "Bergen, Trondheim, CET, CEST",
	"Europe/Paris":                   "Lyon, Marseille, Toulouse, Nice, CET, CEST",
	"Europe/Prague":                  "Brno, CET, CEST",
	"Europe/Rome":                    "Milan, Naples, Turin, Florence, Venice, CET, CEST",
	"Europe/Stockholm":               "Gothenburg, Malmö, CET, CEST",
	"Europe/Vienna":                  "Salzburg, Graz, CET, CEST",
	"Europe/Warsaw":                  "Krakow, Gdansk, Wroclaw, CET, CEST",
	"Europe/Zurich":                  "Geneva, Basel, Bern, CET, CEST",
	"Pacific/Auckland":               "Wellington, Christchurch",
}

// systemTable gives each row of a table of the system that is no remark.
func systemTable(h *Host, name, between string, row func(cells []string)) {
	text, _ := h.File("/usr/share/zoneinfo/" + name)
	for l := range strings.Lines(string(text)) {
		if !strings.HasPrefix(l, "#") {
			row(strings.Split(strings.TrimRight(l, "\n"), between))
		}
	}
}

// countries are their names by their codes, such as "DK". There are none where the table is missing.
func countries(h *Host) map[string]string {
	names := map[string]string{}
	systemTable(h, "iso3166.tab", "\t", func(cells []string) {
		if len(cells) >= 2 {
			names[cells[0]] = cmp.Or(countryNames[cells[1]], cells[1])
		}
	})
	return names
}

// countryOf is the code in a locale: "DK" of "da_DK.UTF-8".
func countryOf(locale string) string {
	_, country, _ := strings.Cut(locale, "_")
	country, _, _ = strings.Cut(country, ".")
	return country
}

// foundBy puts together the other names that a search finds an option by. The tables here have several in one text.
func foundBy(names ...string) []string {
	var all []string
	for _, some := range names {
		for name := range strings.SplitSeq(some, ", ") {
			if name != "" {
				all = append(all, name)
			}
		}
	}
	return all
}
