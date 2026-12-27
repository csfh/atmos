package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

const udisks = Service("org.freedesktop.UDisks2")

// block is a drive, or what is on one.
type block struct {
	Name, Path, Type, Model, Tran string
	Size                          float64
	Rota, RM, Hotplug             bool
	Mountpoints                   []*string
	Children                      []block
}

func blocks(h *Host) ([]block, error) {
	var tree struct{ Blockdevices []block }
	err := askJSON(h, &tree, "lsblk", "-J", "-b", "-o", "NAME,PATH,TYPE,SIZE,MODEL,ROTA,TRAN,RM,HOTPLUG,MOUNTPOINTS")
	return tree.Blockdevices, err
}

// mounted is where a drive and all that is on it can be found.
func (b block) mounted() []string {
	var all []string
	for _, at := range b.Mountpoints {
		if at != nil && *at != "" {
			all = append(all, *at)
		}
	}
	for _, child := range b.Children {
		all = append(all, child.mounted()...)
	}
	return all
}
