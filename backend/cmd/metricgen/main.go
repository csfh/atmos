// Command metricgen writes crates/metrics/src/generated.rs. Run it from the backend directory.
package main

import (
	"log"
	"os"

	"github.com/csfh/atmos/backend/internal/rustgen"
)

func main() {
	if err := os.WriteFile(rustgen.Path, []byte(rustgen.Source()), 0o644); err != nil {
		log.Fatal(err)
	}
}
