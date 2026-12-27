package metrics

import (
	"encoding/binary"
	"errors"
	"math"
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "audio.test", Run: func(h *Host, _ Args) (string, error) {
		return "", play(h, 2, testSound())
	}})
	Offer(Action{Name: "audio.test_microphone", Run: func(h *Host, _ Args) (string, error) {
		// It is in memory only. What records doesn't end well by itself, so the shell takes as much as
		// is needed.
		said, err := h.Do(Do{
			Name: "sh", Args: []string{"-c", `pw-record --raw --format s16 --rate "$1" --channels 1 - | head -c "$2"`, "sh", strconv.Itoa(testRate), strconv.Itoa(saidLong)},
			Within: 8 * time.Second,
		})
		if err != nil {
			return "", errors.New("no sound came from the microphone")
		}
		if err := h.Check(func(*Host) error { return audible(said) }); err != nil {
			return "", err
		}
		return "", play(h, 1, said)
	}})
}

// play plays samples of 16 bits on what is chosen for sound.
func play(h *Host, channels int, sound string) error {
	_, err := h.Do(Do{
		Name: "pw-play", Args: []string{"--raw", "--format", "s16", "--rate", strconv.Itoa(testRate), "--channels", strconv.Itoa(channels), "-"},
		Input: sound,
	})
	return err
}

// audible is whether a recording from the microphone has more in it than the noise of a silent one.
func audible(sound string) error {
	const (
		opening = testRate / 10 * 2 // Many crackle as they are switched on.
		noise   = 100               // of 32767
	)
	if len(sound) < saidLong {
		return errors.New("no sound came from the microphone")
	}
	for i := opening; i+1 < len(sound); i += 2 {
		if v := int(int16(binary.LittleEndian.Uint16([]byte(sound[i : i+2])))); v > noise || v < -noise {
			return nil
		}
	}
	return errors.New("no sound was recorded. Speak louder, or choose another microphone")
}

// testSound is a soft tone on the left and then a higher one on the right, as samples of 16 bits.
func testSound() string {
	const (
		wake = testRate / 4      // Wireless speakers miss the first moment.
		long = testRate * 6 / 10 // of each tone
		loud = 0.25
	)
	out := make([]byte, 0, 4*(2*wake+2*long))
	sample := func(left, right float64) {
		out = binary.LittleEndian.AppendUint16(out, uint16(int16(left*math.MaxInt16)))
		out = binary.LittleEndian.AppendUint16(out, uint16(int16(right*math.MaxInt16)))
	}
	tone := func(i int, pitch float64) float64 {
		at := float64(i) / testRate
		// It swells and fades, or it would click.
		return loud * min(1, at/0.01) * math.Pow(1-float64(i)/long, 2) * math.Sin(2*math.Pi*pitch*at)
	}
	for range wake {
		sample(0, 0)
	}
	for i := range long {
		sample(tone(i, 523.25), 0)
	}
	for i := range long {
		sample(0, tone(i, 659.25))
	}
	for range wake {
		sample(0, 0)
	}
	return string(out)
}

const (
	testRate = 48000
	saidLong = 3 * 2 * testRate // bytes of three seconds
)
