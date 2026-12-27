package pages

var capturePage = Page{
	Slug: "capture", Group: Devices, Label: "Capture",
	About: "Screenshots, screen recordings, and copying from the screen.",
	Sections: []Section{
		{"Screenshots", []Item{
			run("capture.screenshot", "Capture part of the screen", "Drag to select an area, or click a window.", "Capture").given("area", "smart"),
			run("capture.screenshot", "Capture the whole screen", "Captures the screen that this window is on.", "Capture").given("area", "fullscreen"),
			set("capture.screenshot_folder", "Save screenshots in", ""),
			set("capture.screenshot_format", "Screenshot format", "Other formats keep the original PNG for a minute."),
		}},
		{"Copy from the screen", []Item{
			run("capture.text", "Copy text", "Drag to select an area. The text in it is copied, also from pictures and videos.", "Select"),
			run("capture.qr", "Scan a QR code", "Drag to select the code. What it contains is copied, such as a web address.", "Select"),
			run("capture.color", "Pick a color", "Click anywhere on the screen. The code of that color is copied, such as #89b4fa.", "Pick"),
		}},
		{"Clipboard", []Item{
			run("capture.show_clipboard", "Clipboard history", "Shows what you copied last. The trash button in that window clears it.", "Show"),
		}},
		{"Screen recordings", []Item{
			run("capture.record", "Record part of the screen", "Drag to select an area, or click a window.", "Record").given("fullscreen", false),
			run("capture.record", "Record the whole screen", "Records the screen that this window is on.", "Record").given("fullscreen", true),
			with("capture.recording", "Recording status", "",
				whileOn(run("capture.stop", "Stop recording", "", "Stop"))),
			set("capture.recording_sound", "Recording sound", "Desktop is the sound that your programs play."),
			set("capture.recording_webcam", "Webcam picture", "Shown in the bottom right corner of recordings."),
			set("capture.recording_folder", "Save recordings in", ""),
			set("capture.recording_format", "Recording format", "GIFs have no sound, so an MP4 is kept too."),
		}},
		{"Webcam", []Item{
			set("capture.webcam_use", "Programs using the webcam", ""),
		}},
		{"Screen sharing", []Item{
			set("capture.share_rate", "Frame rate", "Fewer take less of your connection. A change ends what is being shared."),
			set("capture.remember_share", "Remember what an app may share", "It can share the same window again without asking. A change ends what is being shared."),
		}},
		{"Related", []Item{
			link("sound"),
			link("camera"),
		}},
	},
}
