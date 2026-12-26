//! The pages in the group Devices of the sidebar.

use super::CLOSES;
use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::pages::Columns::{Switches, Value};
use crate::pages::buttons::run;
use crate::pages::section::{set, with};
use crate::pages::tables::list;
use crate::pages::{Arg, Drawing, Item, While, lists};
use crate::state::{Asks, Field};

page! { SOUND
    "Output" [
        set(M::AudioOutput, "Output device", ""),
        set(M::AudioVolume, "Volume", ""),
        set(M::AudioMuted, "Mute", ""),
        run(Action::AudioTest, "Test the sound", "Plays a tone on the left, then one on the right.", "Play").item(),
    ]
    "Program volume" [list(&[M::AudioPrograms], lists::sounding, "No programs are playing sound").item()]
    "Microphone" [
        set(M::AudioInput, "Input device", ""),
        set(M::AudioMicrophoneVolume, "Microphone volume", ""),
        set(M::AudioMicrophoneMuted, "Mute microphone", ""),
        set(M::AudioMicrophoneUse, "Programs using the microphone", ""),
        run(Action::AudioTestMicrophone, "Test the microphone", "Records for 3 seconds, then plays it back.", "Record").item(),
    ]
    "Headphones and headsets" [
        set(M::AudioMono, "Mono sound", "Plays both channels on both sides, for listening with one ear."),
        set(M::AudioMuteWhenUnplugged, "Mute when headphones are unplugged", "Keeps the speakers from playing on out loud."),
        set(M::AudioMuteWhenBluetoothLeaves, "Mute when Bluetooth headphones disconnect", ""),
        set(M::AudioHeadsetMicrophone, "Use the microphone of Bluetooth headsets", "Switches to it when an app records. Everything sounds worse meanwhile."),
    ]
    "Sound cards" [list(&[M::AudioCards], lists::sound_cards, "No sound card").item()]
    "Quality and delay" [
        set(M::AudioSampleRates, "Sample rates", "With more than one, music plays at its own rate."),
        set(M::AudioBuffer, "Buffer", "A small one has less delay, but the sound may crackle."),
    ]
    "Troubleshooting" [
        run(Action::AudioRestart, "Restart audio", "Use this when sound stops working. Anything that is playing is interrupted.", "Restart").item(),
    ]
    "Related" [Item::Link(Hub::Capture), Item::Link(Hub::Bluetooth)]
}

page! { FILM
    "Color and motion" [
        Item::Note("A new color, depth, refresh rate, or profile is undone after 15 seconds unless you keep it, in case the screen goes dark."),
        list(&[M::FilmDisplays], lists::film_displays, "No display was found").item(),
    ]
    "Full-screen videos and games" [
        set(M::FilmAutoHdr, "Automatic HDR", "Switches the display to HDR while something in HDR fills the screen."),
        set(M::FilmDirectScanout, "Direct scanout", "Less delay in full screen. Asks you to confirm."),
    ]
    "Video player" [
        set(M::FilmDecoding, "Decode videos with", "For mpv. The graphics card uses less power."),
        set(M::FilmAudioLanguages, "Audio languages", "For mpv. Language codes, such as en, da. Leave this empty for automatic."),
        set(M::FilmSubtitleLanguages, "Subtitle languages", "For mpv. Language codes, such as en, da. Leave this empty for automatic."),
    ]
    "Related" [Item::Link(Hub::Displays), Item::Link(Hub::Graphics)]
}

page! { CAMERA
    "Webcams" [set(M::CameraConnected, "Connected webcam", "")]
    "Picture" [
        Item::Note("A webcam forgets its settings when it is unplugged. Atmos sets them again when it is back."),
        list(&[M::CameraControls], lists::webcams, "This webcam has no settings").item(),
    ]
    "Related" [Item::Link(Hub::Capture)]
}

page! { CAPTURE
    "Screenshots" [
        run(Action::CaptureScreenshot, "Capture part of the screen", "Drag to select an area, or click a window.", "Capture")
            .args(&[("area", Arg::Text("smart"))]).item(),
        run(Action::CaptureScreenshot, "Capture the whole screen", "Captures the screen that this window is on.", "Capture").args(&[("area", Arg::Text("fullscreen"))]).item(),
        set(M::CaptureScreenshotFolder, "Save screenshots in", ""),
        set(M::CaptureScreenshotFormat, "Screenshot format", "Other formats keep the original PNG for a minute."),
    ]
    "Copy from the screen" [
        run(Action::CaptureText, "Copy text", "Drag to select an area. The text in it is copied, also from pictures and videos.", "Select").item(),
        run(Action::CaptureQr, "Scan a QR code", "Drag to select the code. What it contains is copied, such as a web address.", "Select").item(),
        run(Action::CaptureColor, "Pick a color", "Click anywhere on the screen. The code of that color is copied, such as #89b4fa.", "Pick").item(),
    ]
    "Clipboard" [
        run(Action::CaptureShowClipboard, "Clipboard history", "Shows what you copied last. The trash button in that window clears it.", "Show").item(),
    ]
    "Screen recordings" [
        run(Action::CaptureRecord, "Record part of the screen", "Drag to select an area, or click a window.", "Record")
            .args(&[("fullscreen", Arg::Flag(false))]).item(),
        run(Action::CaptureRecord, "Record the whole screen", "Records the screen that this window is on.", "Record")
            .args(&[("fullscreen", Arg::Flag(true))]).item(),
        with(M::CaptureRecording, "Recording status", "", &[
            (While::Is(true), run(Action::CaptureStop, "Stop recording", "", "Stop")),
        ]),
        set(M::CaptureRecordingSound, "Recording sound", "Desktop is the sound that your programs play."),
        set(M::CaptureRecordingWebcam, "Webcam picture", "Shown in the bottom right corner of recordings."),
        set(M::CaptureRecordingFolder, "Save recordings in", ""),
        set(M::CaptureRecordingFormat, "Recording format", "GIFs have no sound, so an MP4 is kept too."),
    ]
    "Webcam" [set(M::CaptureWebcamUse, "Programs using the webcam", "")]
    "Screen sharing" [
        set(M::CaptureShareRate, "Frame rate", "Fewer take less of your connection. A change ends what is being shared."),
        set(M::CaptureRememberShare, "Remember what an app may share", "It can share the same window again without asking. A change ends what is being shared."),
    ]
    "Related" [Item::Link(Hub::Sound), Item::Link(Hub::Camera)]
}

page! { HARDWARE
    "" [Item::Draw(Drawing::Machine, &[M::HardwareForm, M::HardwareModel, M::SystemKernel, M::SystemHostname])]
    "Main components" [
        set(M::HardwareProcessor, "Processor", ""),
        set(M::HardwareThreads, "Processor cores", ""),
        set(M::MemoryTotal, "Memory", "Without what the firmware and graphics reserve."),
        set(M::HardwareMainboard, "Mainboard", ""),
        set(M::HardwareBios, "Firmware", ""),
        set(M::HardwareController, "Embedded controller", "Runs the keyboard, the battery, and the fans."),
        set(M::HardwareNpu, "Neural processor", "Runs AI models with little power."),
    ]
    "Graphics cards" [list(&[M::HardwareGraphics], lists::graphics, "No graphics card").item()]
    "Memory modules" [list(&[M::HardwareMemory], lists::memory, "No memory modules").item()]
    "USB devices" [
        Item::Note("A change asks for your password."),
        list(&[M::HardwareUsb], lists::usb, "No USB devices with settings").item(),
    ]
    "Thunderbolt devices" [list(&[M::HardwareThunderbolt], lists::thunderbolt, "No Thunderbolt device").item()]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Graphics), Item::Link(Hub::Drivers), Item::Link(Hub::Disks), Item::Link(Hub::System)]
}

page! { GRAPHICS
    "Graphics card settings" [
        Item::Note("A change asks for your password, and stays after a restart."),
        list(&[M::GraphicsControls], lists::graphics_controls, "No graphics card with settings").item(),
    ]
    "Shared memory" [
        set(M::GraphicsMemoryLimit, "Shared memory limit", "For built-in graphics. Asks for your password. Applies after a restart."),
    ]
    "Desktop" [set(M::GraphicsDesktopCard, "Card that draws the desktop", "")]
    "Related" [Item::Link(Hub::Film), Item::Link(Hub::Hardware), Item::Link(Hub::Drivers)]
}

page! { DRIVERS
    "Graphics drivers" [
        list(&[M::HardwareGraphics], lists::graphics_drivers, "No graphics card").heads("Graphics card", Value("Driver")).item(),
        set(M::DriversMesa, "Mesa version", "Draws 3D graphics on AMD and Intel cards."),
    ]
    "Firmware updates" [
        run(Action::DriversUpdateFirmware, "Update firmware", "Checks for new firmware and installs it. Opens in a terminal window.", "Update").item(),
        // Only what has an update is listed, whatever else could have one.
        list(&[M::DriversFirmware], lists::firmware, "No firmware updates available").heads("Device", Value("Version")).item(),
    ]
    "Related" [Item::Link(Hub::Hardware), Item::Link(Hub::Graphics)]
}

page! { DISKS
    "Disk space" [
        run(Action::DisksShowUsage, "Disk usage", "Shows which files and folders take up the most space. Opens in disktree.", "Open").item(),
        list(&[M::DisksMounted], lists::mounts, "No mounted disks").item(),
        with(M::DisksTrash, "Trash", "Takes up space until you empty it.", &[
            (While::Not("Empty"), run(Action::DisksEmptyTrash, "Empty the trash", "", "Empty")
                .confirm("Everything in it is deleted for good, also on other drives. This can't be undone.")),
        ]),
        set(M::DisksLogSize, "System log limit", "The oldest messages are deleted beyond this. Asks for your password."),
    ]
    "Drives" [list(&[M::DisksDrives, M::DisksMounted], lists::drives, "No drives").item()]
    "Disk activity" [
        set(M::DiskRead, "Read speed", ""),
        set(M::DiskWritten, "Write speed", ""),
        run(Action::DisksSpeedTest, "Drive speed test", "Tests the drive that holds your home folder. Takes about 20 seconds.", "Start").item(),
    ]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Hardware)]
}

page! { NETWORK
    "Wi-Fi" [
        set(M::NetworkWifi, "Wi-Fi", ""),
        run(Action::NetworkWifiScan, "Scan for networks", "Refreshes the list of nearby networks.", "Scan").item(),
        list(&[M::NetworkWifiNetworks], lists::wifi, "No networks nearby").item(),
        run(Action::NetworkWifiJoin, "Connect to another network", "Use this for a network that hides its name.", "Connect")
            .fields(&[Field::new("name", "Name"), Field::new("password", "Password").secret().optional()]).item(),
    ]
    "Network connection" [
        set(M::NetworkConnection, "Connection type", ""),
        set(M::NetworkLink, "Cable speed", ""),
        set(M::NetworkAddress, "IP address", ""),
        set(M::NetworkGateway, "Router address", ""),
        set(M::NetworkReceived, "Download speed", ""),
        set(M::NetworkSent, "Upload speed", ""),
    ]
    "DNS" [
        set(M::NetworkDns, "DNS provider", "Looks up website addresses. Asks for your password."),
        set(M::NetworkDnsServers, "DNS servers", ""),
        set(M::NetworkDnsOverTls, "Encrypt DNS", "Hides which websites you look up. Asks for your password."),
    ]
    "Connection settings" [list(&[M::NetworkControls], lists::connections, "Not connected to a network").item()]
    "VPN" [list(&[M::NetworkVpns], lists::vpns, "No VPN is set up").heads("Name", Switches("Connected")).item()]
    "Internet speed" [run(Action::NetworkSpeedTest, "Speed test", "Measures your download and upload speed.", "Start").item()]
    // Last, as containers add to it and take from it while they run.
    "Network adapters" [list(&[M::NetworkInterfaces], lists::interfaces, "No network adapters").item()]
    "Related" [Item::Link(Hub::Bluetooth), Item::Link(Hub::Security)]
}

page! { BLUETOOTH
    "Bluetooth adapter" [set(M::BluetoothPowered, "Bluetooth", "")]
    "Paired devices" [list(&[M::BluetoothDevices], lists::paired, "No paired devices").item()]
    "Nearby devices" [
        run(Action::BluetoothScan, "Scan for devices", "Put the device in pairing mode first.", "Scan").item(),
        list(&[M::BluetoothNearby], lists::nearby, "No new devices nearby").item(),
    ]
    "Related" [Item::Link(Hub::Sound), Item::Link(Hub::Network)]
}

page! { POWER
    "Performance" [
        set(M::PowerProfile, "Power profile", "Balances speed and power use."),
        set(M::PowerBoost, "Processor boost", "Faster, but warmer and louder. Asks for your password."),
    ]
    "Battery" [
        set(M::BatteryCharge, "Battery level", ""),
        set(M::BatteryState, "Charging status", ""),
        set(M::BatteryTimeLeft, "Time remaining", ""),
        set(M::BatteryChargeLimit, "Limit charging", "Stops charging before the battery is full, which extends its life."),
    ]
    "Lock, suspend, and shut down" [
        run(Action::PowerLock, "Lock", "Locks the screen. Your programs keep running.", "Lock").item(),
        run(Action::PowerSuspend, "Suspend", "Puts the machine to sleep. Your programs stay open.", "Suspend").item(),
        run(Action::PowerHibernate, "Hibernate", "Turns the machine off. Your programs are open again when you start it.", "Hibernate").item(),
        run(Action::PowerLogOut, "Log out", "Closes your programs. The machine stays on.", "Log out").confirm(CLOSES).item(),
        run(Action::PowerRestart, "Restart", "Closes your programs, and starts the machine again.", "Restart").confirm(CLOSES).item(),
        run(Action::PowerFirmware, "Restart into firmware settings", "Opens the BIOS or UEFI settings when the machine starts again.", "Restart").confirm(CLOSES).item(),
        run(Action::PowerShutDown, "Shut down", "Closes your programs, and turns the machine off.", "Shut down").confirm(CLOSES).item(),
    ]
    "Hibernation" [
        with(M::PowerHibernationSpace, "Reserved disk space", "Hibernating saves your memory here while the machine is off.", &[
            (While::Not("None"), run(Action::PowerRemoveHibernation, "Remove hibernation", "", "Remove")
                .confirm("Frees the reserved disk space. The machine can't hibernate until you set it up again. Opens in a terminal window.")),
        ]),
    ]
    "Power button" [set(M::PowerLight, "Power light", "Asks for your password.")]
    "Related" [Item::Link(Hub::Idle)]
}

page! { IDLE
    "When the machine is idle" [
        set(M::IdleStayAwake, "Stay awake", "Prevents dimming, locking, and suspending while this is on."),
        set(M::IdleDim, "Dim the screen after", "The brightness is restored when you return."),
        set(M::IdleScreensaverEnabled, "Screensaver", ""),
        set(M::IdleScreensaver, "Start the screensaver after", "Counted from your last use of the machine."),
        set(M::IdleLock, "Lock the screen after", "The screen is also locked before suspending."),
        set(M::IdleSuspend, "Suspend after", "Waits while an app keeps the machine awake."),
    ]
    "Screensaver" [
        run(Action::IdleShowScreensaver, "Start the screensaver now", "Fills every display, also while Screensaver is off.", "Start").item(),
        with(M::IdleScreensaverText, "Screensaver text", "Opens in your editor.", &[
            (While::Always, run(Action::IdleEditScreensaver, "Edit the screensaver text", "", "Edit")),
            (While::Says("Custom"), run(Action::IdleRestoreScreensaver, "Restore the Omarchy logo", "", "Restore")
                .confirm("Your text goes to the trash.")),
        ]),
        run(Action::IdleDrawScreensaver, "Make the text from a picture", "Takes a PNG or SVG. A custom text goes to the trash.", "Choose")
            .file(Asks::Open(&["png", "svg"])).item(),
    ]
    "System menu" [set(M::IdleSuspendInMenu, "Show Suspend in the system menu", "Adds Suspend to Omarchy's system menu.")]
    "Related" [Item::Link(Hub::Power)]
}
