// Generated from backend/internal/metrics by `just build`. Do not edit.

use std::time::Duration;

use serde::Deserialize;

use super::Row;

/// Which definitions this was generated from. atmosd says its own when a window connects.
pub const CATALOGUE: &str = "fd0673c3ac4c";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Metric {
    /// `audio.microphone_muted`, a toggle
    AudioMicrophoneMuted,
    /// `audio.muted`, a toggle
    AudioMuted,
    /// `audio.volume`, a level
    AudioVolume,
    /// `bluetooth.devices`, a table
    BluetoothDevices,
    /// `bluetooth.powered`, a toggle
    BluetoothPowered,
    /// `cpu.thread.usage`, a timeseries
    CpuThreadUsage,
    /// `cpu.usage`, a timeseries
    CpuUsage,
    /// `hardware.bios`, a fact
    HardwareBios,
    /// `hardware.model`, a fact
    HardwareModel,
    /// `history.collecting`, a toggle
    HistoryCollecting,
    /// `power.profile`, a choice
    PowerProfile,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Unit {
    Percent,
    Bytes,
    BytesPerSecond,
    Celsius,
    Hertz,
    Watts,
    Rpm,
    Seconds,
    Count,
}

impl Metric {
    pub const ALL: &'static [Metric] = &[
        Metric::AudioMicrophoneMuted,
        Metric::AudioMuted,
        Metric::AudioVolume,
        Metric::BluetoothDevices,
        Metric::BluetoothPowered,
        Metric::CpuThreadUsage,
        Metric::CpuUsage,
        Metric::HardwareBios,
        Metric::HardwareModel,
        Metric::HistoryCollecting,
        Metric::PowerProfile,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Metric::AudioMicrophoneMuted => "audio.microphone_muted",
            Metric::AudioMuted => "audio.muted",
            Metric::AudioVolume => "audio.volume",
            Metric::BluetoothDevices => "bluetooth.devices",
            Metric::BluetoothPowered => "bluetooth.powered",
            Metric::CpuThreadUsage => "cpu.thread.usage",
            Metric::CpuUsage => "cpu.usage",
            Metric::HardwareBios => "hardware.bios",
            Metric::HardwareModel => "hardware.model",
            Metric::HistoryCollecting => "history.collecting",
            Metric::PowerProfile => "power.profile",
        }
    }

    /// What its numbers are measured in.
    pub fn unit(self) -> Option<Unit> {
        match self {
            Metric::AudioVolume => Some(Unit::Percent),
            Metric::CpuThreadUsage => Some(Unit::Percent),
            Metric::CpuUsage => Some(Unit::Percent),
            _ => None,
        }
    }

    /// How often atmosd reads it while a window watches, unless something else says when.
    pub fn every(self) -> Option<Duration> {
        match self {
            Metric::AudioMicrophoneMuted => Some(Duration::from_millis(2000)),
            Metric::AudioMuted => Some(Duration::from_millis(2000)),
            Metric::AudioVolume => Some(Duration::from_millis(2000)),
            Metric::CpuThreadUsage => Some(Duration::from_millis(1000)),
            Metric::CpuUsage => Some(Duration::from_millis(1000)),
            _ => None,
        }
    }
}

/// A row of `bluetooth.devices`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct BluetoothDevicesRow {
    pub address: String,
    pub name: String,
    pub connected: bool,
    pub battery: Option<f64>,
}

impl Row for BluetoothDevicesRow {
    const METRIC: Metric = Metric::BluetoothDevices;
}
