package rows

import (
	"fmt"
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// ShowUsage is a button that shows what takes up the room of a folder.
func ShowUsage(path string) view.Button {
	return press("Show disk usage", view.Run("disks.show_usage", view.Args{"path": path}, path))
}

// Mounts are the file systems that are mounted, and how full each is.
func Mounts(m machine.Machine) []view.Entry {
	rows := m.Rows("disks.mounted")
	// The disk with the home folder is mostly that of the system, which has a button of its own.
	home := slices.ContainsFunc(rows, func(r metric.Row) bool { return r.Text("path") == "/home" })
	var out []view.Entry
	for _, r := range rows {
		out = append(out, mount(r, home))
	}
	return out
}

func mount(r metric.Row, home bool) view.Entry {
	path := r.Text("path")
	size, used, free := r.Number("size"), r.Number("used"), r.Number("free")
	share := 0.0
	if size > 0 {
		share = used / size
	}
	encrypted := ""
	if yes, ok := r["encrypted"].(bool); ok {
		encrypted = "Not encrypted"
		if yes {
			encrypted = "Encrypted"
		}
	}
	e := view.Entry{
		Key: path, Title: r.Text("title"), Level: &share, Alert: r.Flag("full"),
		Detail: view.Details(path, encrypted, r.Text("device"), r.Text("kind")),
		Value:  fmt.Sprintf("%s of %s free", words.Storage(free), words.Whole(words.Storage(size))),
	}
	if r.Flag("explorable") && (path != "/" || home) {
		e.Asides = []view.Button{ShowUsage(path)}
	}
	return e
}
