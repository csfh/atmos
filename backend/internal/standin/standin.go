// Package standin stands in for atmosd in tests of the window. It says of a machine what atmosd would, with the same
// packages, but the test says what the machine is like, and nothing is told before the test asks for it.
package standin

import (
	"bufio"
	"errors"
	"fmt"
	"io"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/wire"
)

// Standin is what one window talks to.
type Standin struct {
	to   *bufio.Writer
	on   machine.Machine
	past past
	open shown
	// asked is what the window has asked for that changes something, by its id.
	asked map[any]pages.Asked
}

// Serve does what it is asked until there is nothing more to read.
func Serve(on machine.Machine, from io.Reader, to io.Writer) error {
	s := &Standin{to: bufio.NewWriter(to), on: on, past: past{}, asked: map[any]pages.Asked{}}
	s.on.Recent = map[string][]machine.Sample{}
	from = bufio.NewReader(from)
	for {
		body, err := wire.Read(from)
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		var req protocol.Request
		if err := wire.Decode(body, &req); err != nil {
			return err
		}
		req.Value = wire.Plain(req.Value)
		do, ok := operations[req.Op]
		if !ok {
			return fmt.Errorf("the stand-in for atmosd can't %s", req.Op)
		}
		if err := do(s, req); err != nil {
			return fmt.Errorf("%s %s: %w", req.Op, req.Key, err)
		}
		if err := s.to.Flush(); err != nil {
			return err
		}
	}
}

// operations are those of atmosd that only ask, and what a test says of the machine.
var operations = map[string]func(*Standin, protocol.Request) error{
	"frame.open":   (*Standin).openFrame,
	"pages.open":   (*Standin).openPage,
	"pages.search": (*Standin).seek,
	"search.open":  (*Standin).openSearch,
	"search.close": (*Standin).closeSearch,

	"dialog.check":   (*Standin).checkDialog,
	"search.options": (*Standin).searchOptions,
	"displays.move":  (*Standin).moveDisplay,

	"machine.put":     (*Standin).put,
	"machine.get":     (*Standin).get,
	"machine.metrics": (*Standin).metrics,
	"machine.history": (*Standin).putHistory,
	"machine.tell":    (*Standin).tell,
	"machine.typed":   (*Standin).typed,
	"machine.asked":   (*Standin).note,
	"machine.done":    (*Standin).done,
	"machine.failed":  (*Standin).failed,
}

func (s *Standin) send(message any) error {
	text, err := wire.Encode(message)
	if err != nil {
		return err
	}
	_, err = s.to.Write(text)
	return err
}

func (s *Standin) event(name string, of any) error {
	return s.send(protocol.Event{Event: name, Result: of})
}

func (s *Standin) answer(req protocol.Request, result any) error {
	return s.send(protocol.OK(req.ID, result))
}

// known is a metric that there is.
func known(name string) error {
	if _, ok := metric.Named(name); !ok {
		return errors.New("there is no such metric")
	}
	return nil
}
