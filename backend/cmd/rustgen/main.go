// Command rustgen writes what the window and atmosd both have to know in Rust as well. Run it from the backend directory.
package main

import (
	"log"
	"os"

	"github.com/csfh/atmos/backend/internal/rustgen"
)

func main() {
	for _, file := range rustgen.Files {
		if err := os.WriteFile(file.Path, []byte(file.Source()), 0o644); err != nil {
			log.Fatal(err)
		}
	}
}
