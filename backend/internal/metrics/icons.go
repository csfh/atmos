package metrics

import (
	"path"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// iconSize is how large an icon is at least, in pixels, where there is a choice. The window draws
// them at 28 points, which is twice that on a sharp screen.
const iconSize = 56

// systemIcons are the folders where apps bring their icons.
var systemIcons = []string{flatpaks + "/icons", "/usr/share/icons"}

// icons finds the pictures that desktop entries name. It prefers what Omarchy's launcher does, or an app would
// look different here: a drawing goes first, and among those one of the user, where Omarchy puts icons in the
// colors of the theme.
type icons struct {
	h  *Host
	in previewer
	// vector has the drawing for each name in the hicolor theme, where every app has to have its own icon, and
	// best the picture of the size that suits best.
	best, vector map[string]string
}

func newIcons(h *Host, folders ...string) *icons {
	if len(folders) == 0 {
		folders = append([]string{h.Home(".local/share/icons"), h.Home(ownFlatpaks + "/icons")}, systemIcons...)
	}
	out := &icons{h: h, in: newPreviewer(h), best: map[string]string{}, vector: map[string]string{}}
	sizes := map[string]int{}
	for _, root := range folders {
		sizesOf, _ := h.List(path.Join(root, "hicolor"))
		for _, folder := range sizesOf {
			size := 0
			if width, _, ok := strings.Cut(folder, "x"); ok {
				size, _ = strconv.Atoi(width)
			}
			if size == 0 && folder != "scalable" || strings.Contains(folder, "@") {
				continue
			}
			dir := path.Join(root, "hicolor", folder, "apps")
			files, _ := h.List(dir)
			for _, file := range files {
				name, kind := strings.TrimSuffix(file, path.Ext(file)), path.Ext(file)
				switch {
				case kind == ".svg" && out.vector[name] == "":
					out.vector[name] = path.Join(dir, file)
				case kind == ".png" && closer(size, sizes[name]):
					out.best[name], sizes[name] = path.Join(dir, file), size
				}
			}
		}
	}
	for name := range out.vector {
		if sizes[name] < iconSize {
			delete(out.best, name)
		}
	}
	return out
}

// closer is whether a size suits better than the one there is, which is 0 for none.
func closer(size, than int) bool {
	if than < iconSize {
		return size > than
	}
	return size >= iconSize && size < than
}

// of is a PNG or JPEG of the icon that an entry names, or "" while there is none.
func (i *icons) of(name string) string {
	if name == "" {
		return ""
	}
	file := name
	if !path.IsAbs(name) {
		// Some say what kind of file it is, which they shouldn't.
		if kind := path.Ext(name); kind == ".png" || kind == ".svg" {
			name = strings.TrimSuffix(name, kind)
		}
		if small := i.drawn(i.vector[name]); small != "" {
			return small
		}
		file = i.best[name]
		for _, other := range []string{"/usr/share/pixmaps/" + name + ".png", "/usr/share/pixmaps/" + name + ".svg"} {
			if file == "" && other != "" && i.h.Exists(other) {
				file = other
			}
		}
	}
	switch strings.ToLower(path.Ext(file)) {
	case ".png", ".jpg", ".jpeg":
		if i.h.Exists(file) {
			return file
		}
	case ".svg":
		return i.drawn(file)
	}
	return ""
}

// drawn is a picture of a drawing, or "" while there is none.
func (i *icons) drawn(file string) string {
	if file == "" {
		return ""
	}
	return i.in.of(file)
}
