package metric

// Unit is what a value is measured in. Its fields are private, so outside this package only the
// units below exist: a string, a number or a made-up Unit does not compile.
//
// They are all base units. A callback converts once, when it reads; the window does the
// formatting.
type Unit struct {
	id   string
	rate bool
}

var (
	Percent        = Unit{id: "percent"}
	Bytes          = Unit{id: "bytes"}
	BytesPerSecond = Unit{id: "bytes_per_second", rate: true}
	Celsius        = Unit{id: "celsius"}
	Hertz          = Unit{id: "hertz"}
	Watts          = Unit{id: "watts"}
	RPM            = Unit{id: "rpm"}
	Seconds        = Unit{id: "seconds"}
	Count          = Unit{id: "count"}
)

// Units lists every unit, for the Rust generator.
func Units() []Unit {
	return []Unit{Percent, Bytes, BytesPerSecond, Celsius, Hertz, Watts, RPM, Seconds, Count}
}

func (u Unit) String() string               { return u.id }
func (u Unit) MarshalText() ([]byte, error) { return []byte(u.id), nil }
