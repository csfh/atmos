package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"

	"github.com/csfh/atmos/backend/internal/wire"
)

// talk shows a conversation with the running atmosd as text: requests go in as lines of JSON, and
// whatever it sends comes out as such. It goes on after the last request until atmosd hangs up or
// somebody interrupts.
func talk(socket string, in io.Reader, out io.Writer) error {
	conn, err := dial(socket)
	if err != nil {
		return err
	}
	defer conn.Close()
	go func() {
		requests := json.NewDecoder(in)
		for {
			request, err := wire.JSON(requests)
			if err != nil {
				if !errors.Is(err, io.EOF) {
					fmt.Fprintln(os.Stderr, err)
				}
				return
			}
			message, err := wire.Encode(request)
			if err == nil {
				_, err = conn.Write(message)
			}
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				return
			}
		}
	}()
	lines := json.NewEncoder(out)
	messages := bufio.NewReader(conn)
	for {
		body, err := wire.Read(messages)
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		var message any
		if err := wire.Decode(body, &message); err != nil {
			return err
		}
		if err := lines.Encode(wire.Plain(message)); err != nil {
			return err
		}
	}
}
