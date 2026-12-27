package daemon

import (
	"context"
	"errors"
	"strings"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// fontLimit is the size of the largest font that a window is sent. It leaves room to the longest message.
const fontLimit = 14 << 20

// font is a font with its file, for a window to draw with.
type font struct {
	Family string `json:"family"`
	Data   []byte `json:"data"`
}

// codeFont hands over the font that is set for terminals, in which the window writes code. A window asks for it before
// it opens.
func (s *session) codeFont(_ context.Context, req protocol.Request) {
	s.later(req, func() (any, error) { return codeFont(metric.NewHost(s.daemon.Root, time.Now())) })
}

func codeFont(h *metric.Host) (font, error) {
	found, err := h.Command("fc-match", "--format=%{family[0]}|%{file}", "monospace")
	if err != nil {
		return font{}, err
	}
	family, file, ok := strings.Cut(strings.TrimSpace(found), "|")
	if !ok || family == "" || file == "" {
		return font{}, errors.New("there is no font for code")
	}
	data, err := h.File(file)
	if err != nil {
		return font{}, err
	}
	if len(data) == 0 || len(data) > fontLimit {
		return font{}, errors.New("the font for code can't be sent: " + family)
	}
	return font{family, data}, nil
}
