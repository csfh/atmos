package main

import (
	"go/parser"
	"go/token"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

// What Atmos shows or sets of the system goes through the running atmosd. So of what this program can be started for,
// only the service reaches the machine, and all else asks that over the socket.
func TestOnlyTheServiceReachesTheMachine(t *testing.T) {
	service := []string{"machine.go", "older.go", "serve.go"}
	files, err := filepath.Glob("*.go")
	if err != nil || len(files) < len(service) {
		t.Fatal(files, err)
	}
	var reach []string
	for _, name := range files {
		if strings.HasSuffix(name, "_test.go") {
			continue
		}
		file, err := parser.ParseFile(token.NewFileSet(), name, nil, parser.ImportsOnly)
		if err != nil {
			t.Fatal(err)
		}
		for _, of := range file.Imports {
			path := strings.Trim(of.Path.Value, `"`)
			if strings.HasSuffix(path, "/internal/metric") || strings.HasSuffix(path, "/internal/metrics") || path == "os/exec" {
				reach = append(reach, name)
				break
			}
		}
	}
	if !slices.Equal(reach, service) {
		t.Errorf("%v reach the machine, and only %v are the service", reach, service)
	}
}
