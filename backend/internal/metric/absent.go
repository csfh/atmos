package metric

// Absent is the error for something this machine doesn't have. It is reported as unavailable,
// not as a failure.
func Absent(why string) error { return &absent{why: why} }

// Lacks is Absent for a thing by its name, such as "battery", for who has to know what it is that isn't there.
func Lacks(thing string) error { return &absent{why: "no " + thing, lacks: thing} }

// Mendable is Absent for a thing that isn't ready, with what makes it so.
func Mendable(thing, why string, by *Step) error { return &absent{why, thing, by} }

type absent struct {
	why, lacks string
	mend       *Step
}

func (a *absent) Error() string { return a.why }
