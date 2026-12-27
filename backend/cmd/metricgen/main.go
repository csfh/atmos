// Command metricgen writes the files of crates/metrics that say in Rust what atmosd says in Go. Run it from the backend
// directory.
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
