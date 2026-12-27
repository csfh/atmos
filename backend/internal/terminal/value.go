package terminal

import (
	"errors"
	"math"
	"strconv"
)

// flag is a switch as people type it.
func flag(typed string) (any, error) {
	switch typed {
	case "on", "true", "yes":
		return true, nil
	case "off", "false", "no":
		return false, nil
	}
	return nil, errors.New("on or off, not " + typed)
}

func number(typed string) (any, error) {
	v, err := strconv.ParseFloat(typed, 64)
	if err != nil || math.IsInf(v, 0) || math.IsNaN(v) {
		return nil, errors.New("a number, not " + typed)
	}
	return v, nil
}
