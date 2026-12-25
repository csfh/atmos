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
    "Troubleshooting" [
        run(Action::AudioRestart, "Restart audio", "Use this when sound stops working. Anything that is playing is interrupted.", "Restart").item(),
    ]
    "Related" [Item::Link(Hub::Capture), Item::Link(Hub::Bluetooth)]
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
    "Related" [Item::Link(Hub::Sound)]
}

page! { HARDWARE
    "" [Item::Draw(Drawing::Machine, &[M::HardwareForm, M::HardwareModel, M::SystemKernel, M::SystemHostname])]
    "Main components" [
        set(M::HardwareProcessor, "Processor", ""),
        set(M::HardwareThreads, "Processor cores", ""),
        set(M::MemoryTotal, "Memory", "Without what the firmware and graphics reserve."),
        set(M::HardwareMainboard, "Mainboard", ""),
        set(M::HardwareBios, "Firmware", ""),
    ]
    "Graphics cards" [list(&[M::HardwareGraphics], lists::graphics, "No graphics card").item()]
    "Memory modules" [list(&[M::HardwareMemory], lists::memory, "No memory modules").item()]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Drivers), Item::Link(Hub::Disks), Item::Link(Hub::System)]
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
    "Related" [Item::Link(Hub::Hardware)]
}

page! { DISKS
    "Disk space" [
        run(Action::DisksShowUsage, "Disk usage", "Shows which files and folders take up the most space. Opens in disktree.", "Open").item(),
        list(&[M::DisksMounted], lists::mounts, "No mounted disks").item(),
        with(M::DisksTrash, "Trash", "Takes up space until you empty it.", &[
            (While::Not("Empty"), run(Action::DisksEmptyTrash, "Empty the trash", "", "Empty")
                .confirm("Everything in it is deleted for good, also on other drives. This can't be undone.")),
        ]),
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
        set(M::NetworkAddress, "IP address", ""),
        set(M::NetworkGateway, "Router address", ""),
        set(M::NetworkReceived, "Download speed", ""),
        set(M::NetworkSent, "Upload speed", ""),
    ]
    "DNS" [
        set(M::NetworkDns, "DNS provider", "Looks up website addresses. Asks for your password."),
        set(M::NetworkDnsServers, "DNS servers", ""),
    ]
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
    "Performance" [set(M::PowerProfile, "Power profile", "Balances speed and power use.")]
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
