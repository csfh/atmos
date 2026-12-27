package metric

import (
	"fmt"
	"reflect"
	"strings"

	"github.com/godbus/dbus/v5"
)

// Objects is what a service exports: values by object path, interface and property. Numbers of
// every D-Bus type are float64.
type Objects map[string]map[string]map[string]any

// Objects returns everything a service with an ObjectManager exports.
func (h *Host) Objects(s Service) (Objects, error) { return h.ObjectsAt(s, "/") }

// ObjectsAt is Objects for a service whose manager is not at the root.
func (h *Host) ObjectsAt(s Service, manager string) (Objects, error) {
	return ask(h, "objects "+string(s), func() (Objects, error) {
		if h.root != "" {
			return h.fixture(s)
		}
		var found map[dbus.ObjectPath]map[string]map[string]dbus.Variant
		if err := h.bus.call(s, manager, "org.freedesktop.DBus.ObjectManager.GetManagedObjects", &found); err != nil {
			return nil, err
		}
		out := Objects{}
		for path, interfaces := range found {
			out[string(path)] = map[string]map[string]any{}
			for name, properties := range interfaces {
				plain := map[string]any{}
				for key, v := range properties {
					plain[key] = plainValue(v.Value())
				}
				out[string(path)][name] = plain
			}
		}
		return out, nil
	})
}

// Property returns one property, named with its interface: org.bluez.Adapter1.Powered.
func Property[T float64 | bool | string](h *Host, s Service, path, name string) (T, error) {
	return ask(h, "property "+string(s)+path+" "+name, func() (T, error) {
		var zero T
		i := strings.LastIndexByte(name, '.')
		if i < 0 {
			return zero, fmt.Errorf("%s has no interface", name)
		}
		var v any
		if h.root != "" {
			objects, err := h.fixture(s)
			if err != nil {
				return zero, err
			}
			v = objects[path][name[:i]][name[i+1:]]
		} else {
			var found dbus.Variant
			if err := h.bus.call(s, path, "org.freedesktop.DBus.Properties.Get", &found, name[:i], name[i+1:]); err != nil {
				return zero, err
			}
			v = plainValue(found.Value())
		}
		out, ok := v.(T)
		if !ok {
			return zero, fmt.Errorf("%s is %T, not %T", name, v, zero)
		}
		return out, nil
	})
}

// plainValue is v as it would be out of JSON, which is what fixtures are.
func plainValue(v any) any {
	if words, ok := v.([]string); ok {
		all := make([]any, len(words))
		for i, word := range words {
			all[i] = word
		}
		return all
	}
	r := reflect.ValueOf(v)
	switch {
	case !r.IsValid():
		return nil
	case r.CanInt():
		return float64(r.Int())
	case r.CanUint():
		return float64(r.Uint())
	case r.CanFloat():
		return r.Float()
	case r.Kind() == reflect.String:
		return r.String()
	}
	return v
}
