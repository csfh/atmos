//! What an entry is known by before its name is read.

use crate::hub::Hub;
use crate::metrics::Metric;

/// What an entry is known by before its name is read.
#[derive(Clone, PartialEq, Debug)]
pub enum Mark {
    /// An app, by the file with its icon, or nothing if it has none.
    App(String),
    /// A device, by the word that atmosd has for its kind, or nothing if it doesn't say.
    Device(String),
    /// A Wi-Fi network, by how strong it is.
    Wifi(Strength),
    /// Something of a page.
    Page(Hub),
    /// A program that others can reach, over the network or only on this machine.
    Reach { open: bool },
}

/// How well a Wi-Fi network is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Strength {
    Weak,
    Fair,
    Strong,
}

impl Strength {
    pub fn of(percent: f64) -> Strength {
        match percent {
            p if p >= 70.0 => Strength::Strong,
            p if p >= 40.0 => Strength::Fair,
            _ => Strength::Weak,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Strength::Weak => "Weak",
            Strength::Fair => "Fair",
            Strength::Strong => "Strong",
        }
    }
}

/// Whether the entries of a table have marks.
pub fn marked(table: Metric) -> bool {
    use Metric as M;
    matches!(
        table,
        M::AppsInstalled
            | M::AtmosChanges
            | M::AtmosResetPlan
            | M::AudioPrograms
            | M::AppsStartup
            | M::DockPinned
            | M::AgentsInstalled
            | M::BluetoothDevices
            | M::BluetoothNearby
            | M::DiagnosticsProblems
            | M::DisksDrives
            | M::InputDevices
            | M::NetworkListening
            | M::NetworkWifiNetworks
            | M::SystemProcesses
    )
}
