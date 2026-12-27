// Command standin stands in for atmosd in tests of the window. It takes the file with the readings of the machine that it
// begins with, or nothing for one of which nothing is known, and talks over its input and output.
package main

import (
	"fmt"
	"os"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/standin"
)

func main() {
	on := machine.Machine{Home: machinetest.Home}
	if len(os.Args) > 1 {
		on = machinetest.From(os.Args[1])
	}
	if err := standin.Serve(on, os.Stdin, os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
