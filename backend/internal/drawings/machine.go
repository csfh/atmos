package drawings

import (
	"cmp"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/words"
)

// Device is what a machine is.
type Device struct {
	// Form is the word for its shape, such as "laptop". It is empty until that is known.
	Form  string `json:"form,omitempty"`
	Model Said   `json:"model"`
	// System is what runs on it, as much of it as could be read.
	System Said `json:"system"`
}

// Machine is what this machine is.
func Machine(m machine.Machine) any {
	var system []string
	if name := known(m, "system.hostname"); name != "" {
		system = append(system, name)
	}
	if kernel := known(m, "system.kernel"); kernel != "" {
		system = append(system, "Linux "+kernel)
	}
	form, _ := m.Text("hardware.form")
	out := Device{Form: form, System: Said{Says: strings.Join(system, " · ")}}
	if pending(m, "system.hostname", "system.kernel") {
		out.System = Said{Reading: true}
	}
	if out.Model = read(m, "hardware.model"); !out.Model.Reading {
		out.Model.Says = cmp.Or(words.Remark(m.Reading("hardware.model")), out.Model.Says)
	}
	return out
}
