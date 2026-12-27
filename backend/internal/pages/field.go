package pages

import (
	"github.com/csfh/atmos/backend/internal/view"
)

// field_ is something to type before a button does what it is for.
type field_ view.Field

func field(name, label string) field_ { return field_{Name: name, Label: label} }

func (f field_) secret() field_                { f.Secret = true; return f }
func (f field_) optional() field_              { f.Optional = true; return f }
func (f field_) long() field_                  { f.Long = true; return f }
func (f field_) named() field_                 { f.Named = true; return f }
func (f field_) example(example string) field_ { f.Example = example; return f }
