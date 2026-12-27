package daemon

import (
	"context"
	"encoding/json"
	"errors"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/view"
)

// checkDialog answers with what is to say of a dialog as it is typed in, from what atmosd knows of the machine.
func (s *session) checkDialog(ctx context.Context, req protocol.Request) {
	var ask entering.Ask
	if err := decode(req.Value, &ask); err != nil || ask.Does.Op == "" {
		s.refuse(req, metric.Misasked(errors.New("dialog.check takes the dialog, the call that it is for, and what is typed")))
		return
	}
	if ask.Into != "" && ask.Scale == nil {
		s.refuse(req, metric.Misasked(errors.New("dialog.check takes the scale of the slider that is typed for")))
		return
	}
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		m, err := s.readMachine(ctx, entering.Readings)
		if err != nil {
			return nil, err
		}
		return entering.Check(m, ask), nil
	})
}

// readSlider answers with the value that is typed for a slider of a metric, as it is read and as it is written.
func (s *session) readSlider(_ context.Context, req protocol.Request) {
	of, ok := metric.Named(req.Key)
	text, isText := req.Value.(string)
	if !ok || of.Kind != metric.KindLevel || !isText {
		s.refuse(req, metric.Misasked(errors.New("slider.read takes the name of a slider, and the text typed for it")))
		return
	}
	scale := view.ScaleOf(of)
	v, err := entering.Typed(scale, text)
	if err != nil {
		s.refuse(req, metric.About("value", metric.Misasked(err)))
		return
	}
	s.send(protocol.OK(req.ID, map[string]any{"value": v, "written": scale.Write.Write(v)}))
}

// readMachine is what is known of the machine from these readings, as a client needs them to check what is typed.
func (s *session) readMachine(ctx context.Context, names []string) (machine.Machine, error) {
	readings, err := s.daemon.engine.Get(ctx, names)
	if err != nil {
		return machine.Machine{}, err
	}
	now := machine.Machine{Home: s.daemon.home(), Readings: map[string]metric.Reading{}}
	for _, r := range readings {
		now.Readings[r.Name] = r
	}
	return now, nil
}

// decode is what a request's value is as the type that it is for, which is how JSON has it.
func decode(value any, into any) error {
	text, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return json.Unmarshal(text, into)
}
