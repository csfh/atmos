package server

import (
	"bufio"
	"encoding/json"
	"io"
	"sync"

	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/snapshot"
)

type Server struct {
	platform protocol.Platform
	store    *snapshot.Store
	writeMu  sync.Mutex
}

func New(backend, root string) *Server {
	return &Server{
		platform: protocol.DefaultPlatform(backend),
		store:    snapshot.NewStore(backend, root),
	}
}

func (s *Server) Handle(req protocol.Request) protocol.Envelope {
	switch req.Op {
	case "version":
		return protocol.OK(req.ID, s.platform, protocol.Version)
	case "settings.snapshot":
		group := req.Group
		if group == "" {
			group = "all"
		}
		return protocol.OK(req.ID, s.platform, s.store.Snapshot(group))
	case "settings.set":
		if req.Key == "" {
			return protocol.Err(req.ID, s.platform, "bad_request", "missing key", nil)
		}
		return protocol.OK(req.ID, s.platform, s.store.Set(req.Key, req.Value))
	case "display.snapshot":
		kind := req.Kind
		if kind == "" {
			kind = "live"
		}
		return protocol.OK(req.ID, s.platform, s.store.Display(kind))
	case "watch.set":
		return protocol.OK(req.ID, s.platform, map[string]any{"watching": true})
	case "sub.set":
		holding := make([]string, 0, len(req.Topics))
		for k := range req.Topics {
			holding = append(holding, k)
		}
		return protocol.OK(req.ID, s.platform, map[string]any{"holding": holding})
	default:
		return protocol.Err(req.ID, s.platform, "bad_request", "unknown op: "+req.Op, nil)
	}
}

func (s *Server) Serve(r io.Reader, w io.Writer) error {
	sc := bufio.NewScanner(r)
	sc.Buffer(make([]byte, 0, 64*1024), 4*1024*1024)
	for sc.Scan() {
		line := sc.Bytes()
		if len(line) == 0 {
			continue
		}
		var req protocol.Request
		if err := json.Unmarshal(line, &req); err != nil {
			s.writeJSON(w, protocol.Err(nil, s.platform, "bad_request", "invalid JSON: "+err.Error(), nil))
			continue
		}
		s.writeJSON(w, s.Handle(req))
	}
	return sc.Err()
}

func (s *Server) writeJSON(w io.Writer, v any) {
	b, err := json.Marshal(v)
	if err != nil {
		return
	}
	b = append(b, '\n')
	s.writeMu.Lock()
	_, _ = w.Write(b)
	s.writeMu.Unlock()
}

func (s *Server) Snapshot(group string) map[string]any {
	return s.store.Snapshot(group)
}
