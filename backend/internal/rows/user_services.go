package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// UserServices are the services of the user, in the same order as the system's.
func UserServices(m machine.Machine) []view.Entry {
	return inOrder(true, m.Rows("services.user"))
}
