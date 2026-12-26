package daemon

import (
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"slices"

	"github.com/csfh/atmos/backend/internal/protocol"
)

// picturesAtOnce is how much goes into one answer, besides the last one. It leaves room to the longest message.
const picturesAtOnce = 8 << 20

// picture is a file that a metric names: the icon of an app, a wallpaper in small, or the picture of the account.
type picture struct {
	// Version is another one when the file has changed, and missing when there is nothing to show.
	Version string `json:"version,omitempty"`
	// Data is the file, unless the client has this version.
	Data []byte `json:"data,omitempty"`
}

// pictures reads files for a client, which says what version it has of each, or "". Those that would be too much
// for one answer are left out of it.
func pictures(root string, known map[string]any) map[string]picture {
	found, size := map[string]picture{}, 0
	for _, file := range slices.Sorted(maps.Keys(known)) {
		if size > picturesAtOnce {
			break
		}
		one := readPicture(root, file, known[file])
		found[file] = one
		size += len(one.Data)
	}
	return found
}

func readPicture(root, file string, known any) picture {
	if !filepath.IsAbs(file) {
		return picture{}
	}
	file = filepath.Join(root, file)
	about, err := os.Stat(file)
	if err != nil || !about.Mode().IsRegular() || about.Size() > protocol.PictureLimit {
		return picture{}
	}
	version := fmt.Sprintf("%d-%d", about.ModTime().UnixNano(), about.Size())
	if version == known {
		return picture{Version: version}
	}
	data, err := os.ReadFile(file)
	if err != nil || len(data) == 0 || len(data) > protocol.PictureLimit {
		return picture{}
	}
	return picture{version, data}
}
