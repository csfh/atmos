//! The pages in the group Overview of the sidebar.

use crate::hub::Hub;
use crate::metrics::Metric as M;
use crate::pages::Columns::Amounts;
use crate::pages::section::set;
use crate::pages::tables::list;
use crate::pages::{Drawing, Item, lists};

/// The share of a program is of one thread, that of the machine is of all.
const FULL: &str = "A program that keeps one processor thread fully busy shows 100%.";

page! { HOME
    "This machine" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemRestartNeeded,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft, M::DisksMounted,
    ]), Item::Draw(Drawing::Wellness, &[M::DiagnosticsProblems])]
    "Quick settings" [Item::Draw(Drawing::Quick, &[
        M::AppearanceDark, M::DisplaysNightLight, M::NotificationsDoNotDisturb, M::NetworkWifi, M::BluetoothPowered,
        M::AudioMuted, M::NetworkWifiName, M::BluetoothDevices,
    ])]
    "Favorites" [Item::Draw(Drawing::Favorites, &[])]
}

page! { MONITOR
    "Current usage" [Item::Draw(Drawing::Vitals, &[
        M::CpuUsage, M::SystemLoad, M::MemoryUsage, M::MemoryUsed, M::MemoryTotal, M::SystemUptime, M::SystemRestartNeeded,
        M::HardwareThreads, M::BatteryCharge, M::BatteryState, M::BatteryTimeLeft,
    ])]
    "Processor threads" [Item::Draw(Drawing::Threads, &[M::CpuThreadUsage, M::CpuUsage, M::CpuFrequency])]
    "Memory" [Item::Draw(Drawing::Memory, &[M::MemoryUsed, M::MemoryUsage, M::MemorySwapUsed, M::MemorySwapTotal])]
    "Usage history" [
        Item::Draw(Drawing::Span, &[]),
        Item::Note("Lines show the average. The lighter area reaches up to the highest value."),
        Item::Chart(M::CpuUsage, "Processor usage"),
        Item::Chart(M::SystemLoad, "System load"),
        Item::Chart(M::MemoryUsage, "Memory in use"),
        Item::Chart(M::NetworkReceived, "Download speed"),
        Item::Chart(M::NetworkSent, "Upload speed"),
        Item::Chart(M::DiskRead, "Disk read speed"),
        Item::Chart(M::DiskWritten, "Disk write speed"),
        Item::Chart(M::GpuUsage, "Graphics usage"),
        Item::Chart(M::GpuPower, "Graphics power"),
        Item::Chart(M::SensorsTemperature, "Temperatures"),
        Item::Chart(M::SensorsFans, "Fans"),
        Item::Chart(M::BatteryCharge, "Battery level"),
    ]
    "Busiest programs" [
        Item::Note(FULL),
        list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders(&["Processor", "Memory"])
            .heads("Program", Amounts(["Processor", "Memory"])).item(),
    ]
    "Temperature sensors" [
        list(&[M::SensorsTemperature, M::SensorsLimits], lists::temperatures, "No temperature sensors")
            .find("Search sensors").orders(&["Sensor", "Temperature"])
            .heads("Sensor", Amounts(["Temperature", "Limit"])).item(),
    ]
    "Fan speeds" [list(&[M::SensorsFans], lists::fans, "No fans").item()]
    "Graphics memory in use" [list(&[M::GpuMemoryUsed, M::HardwareGraphics], lists::graphics_memory, "No graphics card reports this").item()]
    "History recording" [
        set(M::HistoryCollecting, "Record history in the background",
            "Keeps recording while Atmos is closed. Turning this off leaves a gap in the charts."),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::Hardware), Item::Link(Hub::Disks)]
}

page! { SENTINEL
    "Needs attention" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Busiest programs" [
        Item::Note(FULL),
        list(&[M::SystemProcesses], lists::processes, "Nothing is running").find("Search programs").orders(&["Processor", "Memory"])
            .heads("Program", Amounts(["Processor", "Memory"])).item(),
    ]
    "Open ports" [
        list(&[M::NetworkListening, M::SecurityFirewall], lists::ports, "No open ports").item(),
        Item::Note("These programs accept connections. Other machines can reach the ones that are open to the network, unless the firewall blocks them."),
    ]
    "Related" [Item::Link(Hub::Monitor), Item::Link(Hub::Security), Item::Link(Hub::Diagnostics)]
}

page! { FAVORITES "Favorite pages" [Item::Draw(Drawing::Favorites, &[])] }
