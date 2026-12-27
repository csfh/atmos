package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
)

// recorded is how many seconds the test of the microphone records, with what starting that takes.
const recorded = 3.1

var soundPage = Page{
	Slug: "sound", Group: Devices, Label: "Sound",
	About: "Volume, speakers, and microphones.",
	Sections: []Section{
		{"Output", []Item{
			set("audio.output", "Output device", ""),
			set("audio.volume", "Volume", ""),
			set("audio.muted", "Mute", ""),
			run("audio.test", "Test the sound", "Plays a tone on the left, then one on the right.", "Play"),
		}},
		{"Program volume", []Item{
			list(rows.Sounding, "No programs are playing sound", "audio.programs"),
		}},
		{"Microphone", []Item{
			set("audio.input", "Input device", ""),
			set("audio.microphone_volume", "Microphone volume", ""),
			set("audio.microphone_muted", "Mute microphone", ""),
			set("audio.microphone_use", "Programs using the microphone", ""),
			run("audio.test_microphone", "Test the microphone", "Records for 3 seconds, then plays it back.", "Record").
				meanwhile(view.Stage{Says: "Speak now…"}, view.Stage{After: recorded, Says: "Playing it back…"}),
		}},
		{"Headphones and headsets", []Item{
			set("audio.mono", "Mono sound", "Plays both channels on both sides, for listening with one ear."),
			set("audio.mute_when_unplugged", "Mute when headphones are unplugged", "Keeps the speakers from playing on out loud."),
			set("audio.mute_when_bluetooth_leaves", "Mute when Bluetooth headphones disconnect", ""),
			set("audio.headset_microphone", "Use the microphone of Bluetooth headsets", "Switches to it when an app records. Everything sounds worse meanwhile."),
		}},
		{"Sound cards", []Item{
			list(rows.SoundCards, "No sound card", "audio.cards"),
		}},
		{"Quality and delay", []Item{
			set("audio.sample_rates", "Sample rates", "With more than one, music plays at its own rate."),
			set("audio.buffer", "Buffer", "A small one has less delay, but the sound may crackle."),
		}},
		{"Troubleshooting", []Item{
			run("audio.restart", "Restart audio", "Use this when sound stops working. Anything that is playing is interrupted.", "Restart"),
		}},
		{"Related", []Item{
			link("capture"),
			link("bluetooth"),
		}},
	},
}
