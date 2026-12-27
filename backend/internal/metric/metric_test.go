package metric

import (
	"fmt"
	"slices"
	"time"
)

func ExampleFingerprint() {
	a := []Metric{{Name: "a.b", Unit: Bytes, When: Every(time.Second)}}
	b := []Metric{{Name: "a.b", Unit: Count, When: Every(time.Second)}}
	fmt.Println(Fingerprint(a) == Fingerprint(slices.Clone(a)), Fingerprint(a) == Fingerprint(b))
	// Output: true false
}
