// Generated from backend/internal/metrics by `just build`. Do not edit.

use std::time::Duration;

use serde::Deserialize;

use super::Row;

/// Which definitions this was generated from. atmosd says its own when a window connects.
pub const CATALOGUE: &str = "ece9a7ca6cac";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Metric {
    /// `accessibility.cursor_size`, a level
    AccessibilityCursorSize,
    /// `accessibility.high_contrast`, a toggle
    AccessibilityHighContrast,
    /// `accessibility.reduce_motion`, a toggle
    AccessibilityReduceMotion,
    /// `accessibility.zoom`, a level
    AccessibilityZoom,
    /// `accounts.full_name`, a text
    AccountsFullName,
    /// `accounts.git_email`, a text
    AccountsGitEmail,
    /// `accounts.git_name`, a text
    AccountsGitName,
    /// `accounts.groups`, a text
    AccountsGroups,
    /// `accounts.picture`, a text
    AccountsPicture,
    /// `accounts.user`, a fact
    AccountsUser,
    /// `agents.installed`, a table
    AgentsInstalled,
    /// `appearance.accent`, a choice
    AppearanceAccent,
    /// `appearance.colors`, a table
    AppearanceColors,
    /// `appearance.dark`, a toggle
    AppearanceDark,
    /// `appearance.font`, a choice
    AppearanceFont,
    /// `appearance.icon_sets`, a table
    AppearanceIconSets,
    /// `appearance.icons`, a choice
    AppearanceIcons,
    /// `appearance.text_size`, a level
    AppearanceTextSize,
    /// `appearance.theme`, a choice
    AppearanceTheme,
    /// `appearance.themes`, a table
    AppearanceThemes,
    /// `appearance.wallpaper`, a choice
    AppearanceWallpaper,
    /// `appearance.wallpaper_intros`, a toggle
    AppearanceWallpaperIntros,
    /// `appearance.wallpapers`, a table
    AppearanceWallpapers,
    /// `apps.installed`, a table
    AppsInstalled,
    /// `apps.startup`, a table
    AppsStartup,
    /// `atmos.changes`, a table
    AtmosChanges,
    /// `atmos.trials`, a table
    AtmosTrials,
    /// `audio.input`, a choice
    AudioInput,
    /// `audio.microphone_muted`, a toggle
    AudioMicrophoneMuted,
    /// `audio.microphone_use`, a text
    AudioMicrophoneUse,
    /// `audio.microphone_volume`, a level
    AudioMicrophoneVolume,
    /// `audio.muted`, a toggle
    AudioMuted,
    /// `audio.output`, a choice
    AudioOutput,
    /// `audio.programs`, a table
    AudioPrograms,
    /// `audio.volume`, a level
    AudioVolume,
    /// `bar.background`, a choice
    BarBackground,
    /// `bar.clock`, a choice
    BarClock,
    /// `bar.clock_side`, a choice
    BarClockSide,
    /// `bar.height`, a level
    BarHeight,
    /// `bar.position`, a choice
    BarPosition,
    /// `bar.visible`, a toggle
    BarVisible,
    /// `bar.weather_location`, a text
    BarWeatherLocation,
    /// `bar.weather_units`, a choice
    BarWeatherUnits,
    /// `bar.week_start`, a choice
    BarWeekStart,
    /// `bar.widgets`, a table
    BarWidgets,
    /// `bar.width`, a level
    BarWidth,
    /// `battery.charge`, a timeseries
    BatteryCharge,
    /// `battery.charge_limit`, a toggle
    BatteryChargeLimit,
    /// `battery.state`, a text
    BatteryState,
    /// `battery.time_left`, a level
    BatteryTimeLeft,
    /// `bluetooth.devices`, a table
    BluetoothDevices,
    /// `bluetooth.nearby`, a table
    BluetoothNearby,
    /// `bluetooth.powered`, a toggle
    BluetoothPowered,
    /// `capture.recording`, a toggle
    CaptureRecording,
    /// `capture.recording_folder`, a text
    CaptureRecordingFolder,
    /// `capture.recording_format`, a choice
    CaptureRecordingFormat,
    /// `capture.recording_sound`, a choice
    CaptureRecordingSound,
    /// `capture.recording_time`, a timeseries
    CaptureRecordingTime,
    /// `capture.recording_webcam`, a choice
    CaptureRecordingWebcam,
    /// `capture.screenshot_folder`, a text
    CaptureScreenshotFolder,
    /// `capture.screenshot_format`, a choice
    CaptureScreenshotFormat,
    /// `capture.webcam_use`, a text
    CaptureWebcamUse,
    /// `cpu.frequency`, a timeseries
    CpuFrequency,
    /// `cpu.thread.usage`, a timeseries
    CpuThreadUsage,
    /// `cpu.usage`, a timeseries
    CpuUsage,
    /// `defaults.agent`, a choice
    DefaultsAgent,
    /// `defaults.browser`, a choice
    DefaultsBrowser,
    /// `defaults.editor`, a choice
    DefaultsEditor,
    /// `defaults.terminal`, a choice
    DefaultsTerminal,
    /// `diagnostics.crashes`, a table
    DiagnosticsCrashes,
    /// `diagnostics.hardware`, a table
    DiagnosticsHardware,
    /// `diagnostics.problems`, a table
    DiagnosticsProblems,
    /// `disk.read`, a timeseries
    DiskRead,
    /// `disk.written`, a timeseries
    DiskWritten,
    /// `disks.drives`, a table
    DisksDrives,
    /// `disks.mounted`, a table
    DisksMounted,
    /// `disks.trash`, a fact
    DisksTrash,
    /// `displays.brightness`, a level
    DisplaysBrightness,
    /// `displays.connected`, a table
    DisplaysConnected,
    /// `displays.light`, a table
    DisplaysLight,
    /// `displays.night_light`, a toggle
    DisplaysNightLight,
    /// `displays.night_light_schedule`, a choice
    DisplaysNightLightSchedule,
    /// `displays.night_light_temperature`, a level
    DisplaysNightLightTemperature,
    /// `dock.apps`, a text
    DockApps,
    /// `dock.background`, a choice
    DockBackground,
    /// `dock.pinned`, a table
    DockPinned,
    /// `dock.position`, a choice
    DockPosition,
    /// `dock.visibility`, a choice
    DockVisibility,
    /// `drivers.firmware`, a table
    DriversFirmware,
    /// `drivers.mesa`, a fact
    DriversMesa,
    /// `environment.variables`, a table
    EnvironmentVariables,
    /// `gpu.memory_used`, a timeseries
    GpuMemoryUsed,
    /// `gpu.power`, a timeseries
    GpuPower,
    /// `gpu.usage`, a timeseries
    GpuUsage,
    /// `hardware.bios`, a fact
    HardwareBios,
    /// `hardware.form`, a fact
    HardwareForm,
    /// `hardware.graphics`, a table
    HardwareGraphics,
    /// `hardware.mainboard`, a fact
    HardwareMainboard,
    /// `hardware.memory`, a table
    HardwareMemory,
    /// `hardware.model`, a fact
    HardwareModel,
    /// `hardware.processor`, a fact
    HardwareProcessor,
    /// `hardware.threads`, a fact
    HardwareThreads,
    /// `history.collecting`, a toggle
    HistoryCollecting,
    /// `hooks.scripts`, a table
    HooksScripts,
    /// `idle.dim`, a level
    IdleDim,
    /// `idle.lock`, a level
    IdleLock,
    /// `idle.screensaver`, a level
    IdleScreensaver,
    /// `idle.screensaver_enabled`, a toggle
    IdleScreensaverEnabled,
    /// `idle.screensaver_text`, a text
    IdleScreensaverText,
    /// `idle.stay_awake`, a toggle
    IdleStayAwake,
    /// `idle.suspend`, a level
    IdleSuspend,
    /// `idle.suspend_in_menu`, a toggle
    IdleSuspendInMenu,
    /// `input.acceleration`, a choice
    InputAcceleration,
    /// `input.caps_lock`, a choice
    InputCapsLock,
    /// `input.compose`, a table
    InputCompose,
    /// `input.devices`, a table
    InputDevices,
    /// `input.disable_while_typing`, a toggle
    InputDisableWhileTyping,
    /// `input.layout`, a choice
    InputLayout,
    /// `input.left_handed`, a toggle
    InputLeftHanded,
    /// `input.natural_scroll`, a toggle
    InputNaturalScroll,
    /// `input.numlock`, a toggle
    InputNumlock,
    /// `input.repeat_delay`, a level
    InputRepeatDelay,
    /// `input.repeat_rate`, a level
    InputRepeatRate,
    /// `input.scroll_factor`, a level
    InputScrollFactor,
    /// `input.sensitivity`, a level
    InputSensitivity,
    /// `input.tap_to_click`, a toggle
    InputTapToClick,
    /// `input.touchpad_natural_scroll`, a toggle
    InputTouchpadNaturalScroll,
    /// `input.touchpad_scroll_factor`, a level
    InputTouchpadScrollFactor,
    /// `keys.shortcuts`, a table
    KeysShortcuts,
    /// `memory.swap_total`, a fact
    MemorySwapTotal,
    /// `memory.swap_used`, a timeseries
    MemorySwapUsed,
    /// `memory.total`, a fact
    MemoryTotal,
    /// `memory.usage`, a timeseries
    MemoryUsage,
    /// `memory.used`, a timeseries
    MemoryUsed,
    /// `network.address`, a text
    NetworkAddress,
    /// `network.connection`, a text
    NetworkConnection,
    /// `network.dns`, a choice
    NetworkDns,
    /// `network.dns_servers`, a text
    NetworkDnsServers,
    /// `network.gateway`, a text
    NetworkGateway,
    /// `network.interfaces`, a table
    NetworkInterfaces,
    /// `network.listening`, a table
    NetworkListening,
    /// `network.received`, a timeseries
    NetworkReceived,
    /// `network.sent`, a timeseries
    NetworkSent,
    /// `network.vpns`, a table
    NetworkVpns,
    /// `network.wifi`, a toggle
    NetworkWifi,
    /// `network.wifi_name`, a text
    NetworkWifiName,
    /// `network.wifi_networks`, a table
    NetworkWifiNetworks,
    /// `notifications.do_not_disturb`, a toggle
    NotificationsDoNotDisturb,
    /// `notifications.reminders`, a table
    NotificationsReminders,
    /// `power.firmware_settings`, a fact
    PowerFirmwareSettings,
    /// `power.hibernation`, a fact
    PowerHibernation,
    /// `power.hibernation_space`, a fact
    PowerHibernationSpace,
    /// `power.profile`, a choice
    PowerProfile,
    /// `profiles.saved`, a table
    ProfilesSaved,
    /// `security.drive_encryption`, a fact
    SecurityDriveEncryption,
    /// `security.fingerprint`, a text
    SecurityFingerprint,
    /// `security.firewall`, a toggle
    SecurityFirewall,
    /// `security.key`, a text
    SecurityKey,
    /// `security.passwordless_docker`, a toggle
    SecurityPasswordlessDocker,
    /// `security.passwordless_start`, a text
    SecurityPasswordlessStart,
    /// `security.passwordless_sudo`, a toggle
    SecurityPasswordlessSudo,
    /// `security.secure_boot`, a fact
    SecuritySecureBoot,
    /// `security.ssh_agent`, a toggle
    SecuritySshAgent,
    /// `security.ssh_command`, a text
    SecuritySshCommand,
    /// `security.ssh_server`, a toggle
    SecuritySshServer,
    /// `security.ssh_sign_in`, a text
    SecuritySshSignIn,
    /// `sensors.fans`, a timeseries
    SensorsFans,
    /// `sensors.limits`, a timeseries
    SensorsLimits,
    /// `sensors.temperature`, a timeseries
    SensorsTemperature,
    /// `services.system`, a table
    ServicesSystem,
    /// `services.user`, a table
    ServicesUser,
    /// `software.packages`, a table
    SoftwarePackages,
    /// `software.updates`, a table
    SoftwareUpdates,
    /// `system.automatic_updates`, a toggle
    SystemAutomaticUpdates,
    /// `system.channel`, a fact
    SystemChannel,
    /// `system.channels`, a table
    SystemChannels,
    /// `system.clock`, a text
    SystemClock,
    /// `system.formats`, a choice
    SystemFormats,
    /// `system.hostname`, a text
    SystemHostname,
    /// `system.kernel`, a fact
    SystemKernel,
    /// `system.language`, a choice
    SystemLanguage,
    /// `system.load`, a timeseries
    SystemLoad,
    /// `system.network_time`, a toggle
    SystemNetworkTime,
    /// `system.omarchy`, a fact
    SystemOmarchy,
    /// `system.processes`, a table
    SystemProcesses,
    /// `system.restart_needed`, a text
    SystemRestartNeeded,
    /// `system.timezone`, a choice
    SystemTimezone,
    /// `system.update_reminder`, a toggle
    SystemUpdateReminder,
    /// `system.uptime`, a timeseries
    SystemUptime,
    /// `tweaks.cache_pressure`, a level
    TweaksCachePressure,
    /// `tweaks.crash_reports`, a toggle
    TweaksCrashReports,
    /// `tweaks.dirty_background`, a level
    TweaksDirtyBackground,
    /// `tweaks.dirty_ratio`, a level
    TweaksDirtyRatio,
    /// `tweaks.file_watches`, a level
    TweaksFileWatches,
    /// `tweaks.swappiness`, a level
    TweaksSwappiness,
    /// `tweaks.trim`, a toggle
    TweaksTrim,
    /// `windows.animations`, a toggle
    WindowsAnimations,
    /// `windows.blur`, a toggle
    WindowsBlur,
    /// `windows.blur_size`, a level
    WindowsBlurSize,
    /// `windows.border`, a level
    WindowsBorder,
    /// `windows.corners`, a choice
    WindowsCorners,
    /// `windows.dim_inactive`, a toggle
    WindowsDimInactive,
    /// `windows.gaps_in`, a level
    WindowsGapsIn,
    /// `windows.gaps_out`, a level
    WindowsGapsOut,
    /// `windows.inactive_opacity`, a level
    WindowsInactiveOpacity,
    /// `windows.layout`, a choice
    WindowsLayout,
    /// `windows.no_gaps`, a toggle
    WindowsNoGaps,
    /// `windows.rounding`, a level
    WindowsRounding,
    /// `windows.shadow`, a toggle
    WindowsShadow,
    /// `windows.single_square`, a toggle
    WindowsSingleSquare,
    /// `windows.transparency`, a choice
    WindowsTransparency,
    /// `workspaces.back_and_forth`, a toggle
    WorkspacesBackAndForth,
    /// `workspaces.layouts`, a table
    WorkspacesLayouts,
    /// `workspaces.open`, a table
    WorkspacesOpen,
    /// `workspaces.rules`, a table
    WorkspacesRules,
    /// `workspaces.swipe`, a toggle
    WorkspacesSwipe,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Timeseries,
    Toggle,
    Choice,
    Level,
    Text,
    Fact,
    Table,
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
    Volts,
    Pixels,
    Points,
    Kelvin,
    Milliseconds,
    PerSecond,
    BitsPerSecond,
    Factor,
    Moment,
}

impl Metric {
    pub const ALL: &'static [Metric] = &[
        Metric::AccessibilityCursorSize,
        Metric::AccessibilityHighContrast,
        Metric::AccessibilityReduceMotion,
        Metric::AccessibilityZoom,
        Metric::AccountsFullName,
        Metric::AccountsGitEmail,
        Metric::AccountsGitName,
        Metric::AccountsGroups,
        Metric::AccountsPicture,
        Metric::AccountsUser,
        Metric::AgentsInstalled,
        Metric::AppearanceAccent,
        Metric::AppearanceColors,
        Metric::AppearanceDark,
        Metric::AppearanceFont,
        Metric::AppearanceIconSets,
        Metric::AppearanceIcons,
        Metric::AppearanceTextSize,
        Metric::AppearanceTheme,
        Metric::AppearanceThemes,
        Metric::AppearanceWallpaper,
        Metric::AppearanceWallpaperIntros,
        Metric::AppearanceWallpapers,
        Metric::AppsInstalled,
        Metric::AppsStartup,
        Metric::AtmosChanges,
        Metric::AtmosTrials,
        Metric::AudioInput,
        Metric::AudioMicrophoneMuted,
        Metric::AudioMicrophoneUse,
        Metric::AudioMicrophoneVolume,
        Metric::AudioMuted,
        Metric::AudioOutput,
        Metric::AudioPrograms,
        Metric::AudioVolume,
        Metric::BarBackground,
        Metric::BarClock,
        Metric::BarClockSide,
        Metric::BarHeight,
        Metric::BarPosition,
        Metric::BarVisible,
        Metric::BarWeatherLocation,
        Metric::BarWeatherUnits,
        Metric::BarWeekStart,
        Metric::BarWidgets,
        Metric::BarWidth,
        Metric::BatteryCharge,
        Metric::BatteryChargeLimit,
        Metric::BatteryState,
        Metric::BatteryTimeLeft,
        Metric::BluetoothDevices,
        Metric::BluetoothNearby,
        Metric::BluetoothPowered,
        Metric::CaptureRecording,
        Metric::CaptureRecordingFolder,
        Metric::CaptureRecordingFormat,
        Metric::CaptureRecordingSound,
        Metric::CaptureRecordingTime,
        Metric::CaptureRecordingWebcam,
        Metric::CaptureScreenshotFolder,
        Metric::CaptureScreenshotFormat,
        Metric::CaptureWebcamUse,
        Metric::CpuFrequency,
        Metric::CpuThreadUsage,
        Metric::CpuUsage,
        Metric::DefaultsAgent,
        Metric::DefaultsBrowser,
        Metric::DefaultsEditor,
        Metric::DefaultsTerminal,
        Metric::DiagnosticsCrashes,
        Metric::DiagnosticsHardware,
        Metric::DiagnosticsProblems,
        Metric::DiskRead,
        Metric::DiskWritten,
        Metric::DisksDrives,
        Metric::DisksMounted,
        Metric::DisksTrash,
        Metric::DisplaysBrightness,
        Metric::DisplaysConnected,
        Metric::DisplaysLight,
        Metric::DisplaysNightLight,
        Metric::DisplaysNightLightSchedule,
        Metric::DisplaysNightLightTemperature,
        Metric::DockApps,
        Metric::DockBackground,
        Metric::DockPinned,
        Metric::DockPosition,
        Metric::DockVisibility,
        Metric::DriversFirmware,
        Metric::DriversMesa,
        Metric::EnvironmentVariables,
        Metric::GpuMemoryUsed,
        Metric::GpuPower,
        Metric::GpuUsage,
        Metric::HardwareBios,
        Metric::HardwareForm,
        Metric::HardwareGraphics,
        Metric::HardwareMainboard,
        Metric::HardwareMemory,
        Metric::HardwareModel,
        Metric::HardwareProcessor,
        Metric::HardwareThreads,
        Metric::HistoryCollecting,
        Metric::HooksScripts,
        Metric::IdleDim,
        Metric::IdleLock,
        Metric::IdleScreensaver,
        Metric::IdleScreensaverEnabled,
        Metric::IdleScreensaverText,
        Metric::IdleStayAwake,
        Metric::IdleSuspend,
        Metric::IdleSuspendInMenu,
        Metric::InputAcceleration,
        Metric::InputCapsLock,
        Metric::InputCompose,
        Metric::InputDevices,
        Metric::InputDisableWhileTyping,
        Metric::InputLayout,
        Metric::InputLeftHanded,
        Metric::InputNaturalScroll,
        Metric::InputNumlock,
        Metric::InputRepeatDelay,
        Metric::InputRepeatRate,
        Metric::InputScrollFactor,
        Metric::InputSensitivity,
        Metric::InputTapToClick,
        Metric::InputTouchpadNaturalScroll,
        Metric::InputTouchpadScrollFactor,
        Metric::KeysShortcuts,
        Metric::MemorySwapTotal,
        Metric::MemorySwapUsed,
        Metric::MemoryTotal,
        Metric::MemoryUsage,
        Metric::MemoryUsed,
        Metric::NetworkAddress,
        Metric::NetworkConnection,
        Metric::NetworkDns,
        Metric::NetworkDnsServers,
        Metric::NetworkGateway,
        Metric::NetworkInterfaces,
        Metric::NetworkListening,
        Metric::NetworkReceived,
        Metric::NetworkSent,
        Metric::NetworkVpns,
        Metric::NetworkWifi,
        Metric::NetworkWifiName,
        Metric::NetworkWifiNetworks,
        Metric::NotificationsDoNotDisturb,
        Metric::NotificationsReminders,
        Metric::PowerFirmwareSettings,
        Metric::PowerHibernation,
        Metric::PowerHibernationSpace,
        Metric::PowerProfile,
        Metric::ProfilesSaved,
        Metric::SecurityDriveEncryption,
        Metric::SecurityFingerprint,
        Metric::SecurityFirewall,
        Metric::SecurityKey,
        Metric::SecurityPasswordlessDocker,
        Metric::SecurityPasswordlessStart,
        Metric::SecurityPasswordlessSudo,
        Metric::SecuritySecureBoot,
        Metric::SecuritySshAgent,
        Metric::SecuritySshCommand,
        Metric::SecuritySshServer,
        Metric::SecuritySshSignIn,
        Metric::SensorsFans,
        Metric::SensorsLimits,
        Metric::SensorsTemperature,
        Metric::ServicesSystem,
        Metric::ServicesUser,
        Metric::SoftwarePackages,
        Metric::SoftwareUpdates,
        Metric::SystemAutomaticUpdates,
        Metric::SystemChannel,
        Metric::SystemChannels,
        Metric::SystemClock,
        Metric::SystemFormats,
        Metric::SystemHostname,
        Metric::SystemKernel,
        Metric::SystemLanguage,
        Metric::SystemLoad,
        Metric::SystemNetworkTime,
        Metric::SystemOmarchy,
        Metric::SystemProcesses,
        Metric::SystemRestartNeeded,
        Metric::SystemTimezone,
        Metric::SystemUpdateReminder,
        Metric::SystemUptime,
        Metric::TweaksCachePressure,
        Metric::TweaksCrashReports,
        Metric::TweaksDirtyBackground,
        Metric::TweaksDirtyRatio,
        Metric::TweaksFileWatches,
        Metric::TweaksSwappiness,
        Metric::TweaksTrim,
        Metric::WindowsAnimations,
        Metric::WindowsBlur,
        Metric::WindowsBlurSize,
        Metric::WindowsBorder,
        Metric::WindowsCorners,
        Metric::WindowsDimInactive,
        Metric::WindowsGapsIn,
        Metric::WindowsGapsOut,
        Metric::WindowsInactiveOpacity,
        Metric::WindowsLayout,
        Metric::WindowsNoGaps,
        Metric::WindowsRounding,
        Metric::WindowsShadow,
        Metric::WindowsSingleSquare,
        Metric::WindowsTransparency,
        Metric::WorkspacesBackAndForth,
        Metric::WorkspacesLayouts,
        Metric::WorkspacesOpen,
        Metric::WorkspacesRules,
        Metric::WorkspacesSwipe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Metric::AccessibilityCursorSize => "accessibility.cursor_size",
            Metric::AccessibilityHighContrast => "accessibility.high_contrast",
            Metric::AccessibilityReduceMotion => "accessibility.reduce_motion",
            Metric::AccessibilityZoom => "accessibility.zoom",
            Metric::AccountsFullName => "accounts.full_name",
            Metric::AccountsGitEmail => "accounts.git_email",
            Metric::AccountsGitName => "accounts.git_name",
            Metric::AccountsGroups => "accounts.groups",
            Metric::AccountsPicture => "accounts.picture",
            Metric::AccountsUser => "accounts.user",
            Metric::AgentsInstalled => "agents.installed",
            Metric::AppearanceAccent => "appearance.accent",
            Metric::AppearanceColors => "appearance.colors",
            Metric::AppearanceDark => "appearance.dark",
            Metric::AppearanceFont => "appearance.font",
            Metric::AppearanceIconSets => "appearance.icon_sets",
            Metric::AppearanceIcons => "appearance.icons",
            Metric::AppearanceTextSize => "appearance.text_size",
            Metric::AppearanceTheme => "appearance.theme",
            Metric::AppearanceThemes => "appearance.themes",
            Metric::AppearanceWallpaper => "appearance.wallpaper",
            Metric::AppearanceWallpaperIntros => "appearance.wallpaper_intros",
            Metric::AppearanceWallpapers => "appearance.wallpapers",
            Metric::AppsInstalled => "apps.installed",
            Metric::AppsStartup => "apps.startup",
            Metric::AtmosChanges => "atmos.changes",
            Metric::AtmosTrials => "atmos.trials",
            Metric::AudioInput => "audio.input",
            Metric::AudioMicrophoneMuted => "audio.microphone_muted",
            Metric::AudioMicrophoneUse => "audio.microphone_use",
            Metric::AudioMicrophoneVolume => "audio.microphone_volume",
            Metric::AudioMuted => "audio.muted",
            Metric::AudioOutput => "audio.output",
            Metric::AudioPrograms => "audio.programs",
            Metric::AudioVolume => "audio.volume",
            Metric::BarBackground => "bar.background",
            Metric::BarClock => "bar.clock",
            Metric::BarClockSide => "bar.clock_side",
            Metric::BarHeight => "bar.height",
            Metric::BarPosition => "bar.position",
            Metric::BarVisible => "bar.visible",
            Metric::BarWeatherLocation => "bar.weather_location",
            Metric::BarWeatherUnits => "bar.weather_units",
            Metric::BarWeekStart => "bar.week_start",
            Metric::BarWidgets => "bar.widgets",
            Metric::BarWidth => "bar.width",
            Metric::BatteryCharge => "battery.charge",
            Metric::BatteryChargeLimit => "battery.charge_limit",
            Metric::BatteryState => "battery.state",
            Metric::BatteryTimeLeft => "battery.time_left",
            Metric::BluetoothDevices => "bluetooth.devices",
            Metric::BluetoothNearby => "bluetooth.nearby",
            Metric::BluetoothPowered => "bluetooth.powered",
            Metric::CaptureRecording => "capture.recording",
            Metric::CaptureRecordingFolder => "capture.recording_folder",
            Metric::CaptureRecordingFormat => "capture.recording_format",
            Metric::CaptureRecordingSound => "capture.recording_sound",
            Metric::CaptureRecordingTime => "capture.recording_time",
            Metric::CaptureRecordingWebcam => "capture.recording_webcam",
            Metric::CaptureScreenshotFolder => "capture.screenshot_folder",
            Metric::CaptureScreenshotFormat => "capture.screenshot_format",
            Metric::CaptureWebcamUse => "capture.webcam_use",
            Metric::CpuFrequency => "cpu.frequency",
            Metric::CpuThreadUsage => "cpu.thread.usage",
            Metric::CpuUsage => "cpu.usage",
            Metric::DefaultsAgent => "defaults.agent",
            Metric::DefaultsBrowser => "defaults.browser",
            Metric::DefaultsEditor => "defaults.editor",
            Metric::DefaultsTerminal => "defaults.terminal",
            Metric::DiagnosticsCrashes => "diagnostics.crashes",
            Metric::DiagnosticsHardware => "diagnostics.hardware",
            Metric::DiagnosticsProblems => "diagnostics.problems",
            Metric::DiskRead => "disk.read",
            Metric::DiskWritten => "disk.written",
            Metric::DisksDrives => "disks.drives",
            Metric::DisksMounted => "disks.mounted",
            Metric::DisksTrash => "disks.trash",
            Metric::DisplaysBrightness => "displays.brightness",
            Metric::DisplaysConnected => "displays.connected",
            Metric::DisplaysLight => "displays.light",
            Metric::DisplaysNightLight => "displays.night_light",
            Metric::DisplaysNightLightSchedule => "displays.night_light_schedule",
            Metric::DisplaysNightLightTemperature => "displays.night_light_temperature",
            Metric::DockApps => "dock.apps",
            Metric::DockBackground => "dock.background",
            Metric::DockPinned => "dock.pinned",
            Metric::DockPosition => "dock.position",
            Metric::DockVisibility => "dock.visibility",
            Metric::DriversFirmware => "drivers.firmware",
            Metric::DriversMesa => "drivers.mesa",
            Metric::EnvironmentVariables => "environment.variables",
            Metric::GpuMemoryUsed => "gpu.memory_used",
            Metric::GpuPower => "gpu.power",
            Metric::GpuUsage => "gpu.usage",
            Metric::HardwareBios => "hardware.bios",
            Metric::HardwareForm => "hardware.form",
            Metric::HardwareGraphics => "hardware.graphics",
            Metric::HardwareMainboard => "hardware.mainboard",
            Metric::HardwareMemory => "hardware.memory",
            Metric::HardwareModel => "hardware.model",
            Metric::HardwareProcessor => "hardware.processor",
            Metric::HardwareThreads => "hardware.threads",
            Metric::HistoryCollecting => "history.collecting",
            Metric::HooksScripts => "hooks.scripts",
            Metric::IdleDim => "idle.dim",
            Metric::IdleLock => "idle.lock",
            Metric::IdleScreensaver => "idle.screensaver",
            Metric::IdleScreensaverEnabled => "idle.screensaver_enabled",
            Metric::IdleScreensaverText => "idle.screensaver_text",
            Metric::IdleStayAwake => "idle.stay_awake",
            Metric::IdleSuspend => "idle.suspend",
            Metric::IdleSuspendInMenu => "idle.suspend_in_menu",
            Metric::InputAcceleration => "input.acceleration",
            Metric::InputCapsLock => "input.caps_lock",
            Metric::InputCompose => "input.compose",
            Metric::InputDevices => "input.devices",
            Metric::InputDisableWhileTyping => "input.disable_while_typing",
            Metric::InputLayout => "input.layout",
            Metric::InputLeftHanded => "input.left_handed",
            Metric::InputNaturalScroll => "input.natural_scroll",
            Metric::InputNumlock => "input.numlock",
            Metric::InputRepeatDelay => "input.repeat_delay",
            Metric::InputRepeatRate => "input.repeat_rate",
            Metric::InputScrollFactor => "input.scroll_factor",
            Metric::InputSensitivity => "input.sensitivity",
            Metric::InputTapToClick => "input.tap_to_click",
            Metric::InputTouchpadNaturalScroll => "input.touchpad_natural_scroll",
            Metric::InputTouchpadScrollFactor => "input.touchpad_scroll_factor",
            Metric::KeysShortcuts => "keys.shortcuts",
            Metric::MemorySwapTotal => "memory.swap_total",
            Metric::MemorySwapUsed => "memory.swap_used",
            Metric::MemoryTotal => "memory.total",
            Metric::MemoryUsage => "memory.usage",
            Metric::MemoryUsed => "memory.used",
            Metric::NetworkAddress => "network.address",
            Metric::NetworkConnection => "network.connection",
            Metric::NetworkDns => "network.dns",
            Metric::NetworkDnsServers => "network.dns_servers",
            Metric::NetworkGateway => "network.gateway",
            Metric::NetworkInterfaces => "network.interfaces",
            Metric::NetworkListening => "network.listening",
            Metric::NetworkReceived => "network.received",
            Metric::NetworkSent => "network.sent",
            Metric::NetworkVpns => "network.vpns",
            Metric::NetworkWifi => "network.wifi",
            Metric::NetworkWifiName => "network.wifi_name",
            Metric::NetworkWifiNetworks => "network.wifi_networks",
            Metric::NotificationsDoNotDisturb => "notifications.do_not_disturb",
            Metric::NotificationsReminders => "notifications.reminders",
            Metric::PowerFirmwareSettings => "power.firmware_settings",
            Metric::PowerHibernation => "power.hibernation",
            Metric::PowerHibernationSpace => "power.hibernation_space",
            Metric::PowerProfile => "power.profile",
            Metric::ProfilesSaved => "profiles.saved",
            Metric::SecurityDriveEncryption => "security.drive_encryption",
            Metric::SecurityFingerprint => "security.fingerprint",
            Metric::SecurityFirewall => "security.firewall",
            Metric::SecurityKey => "security.key",
            Metric::SecurityPasswordlessDocker => "security.passwordless_docker",
            Metric::SecurityPasswordlessStart => "security.passwordless_start",
            Metric::SecurityPasswordlessSudo => "security.passwordless_sudo",
            Metric::SecuritySecureBoot => "security.secure_boot",
            Metric::SecuritySshAgent => "security.ssh_agent",
            Metric::SecuritySshCommand => "security.ssh_command",
            Metric::SecuritySshServer => "security.ssh_server",
            Metric::SecuritySshSignIn => "security.ssh_sign_in",
            Metric::SensorsFans => "sensors.fans",
            Metric::SensorsLimits => "sensors.limits",
            Metric::SensorsTemperature => "sensors.temperature",
            Metric::ServicesSystem => "services.system",
            Metric::ServicesUser => "services.user",
            Metric::SoftwarePackages => "software.packages",
            Metric::SoftwareUpdates => "software.updates",
            Metric::SystemAutomaticUpdates => "system.automatic_updates",
            Metric::SystemChannel => "system.channel",
            Metric::SystemChannels => "system.channels",
            Metric::SystemClock => "system.clock",
            Metric::SystemFormats => "system.formats",
            Metric::SystemHostname => "system.hostname",
            Metric::SystemKernel => "system.kernel",
            Metric::SystemLanguage => "system.language",
            Metric::SystemLoad => "system.load",
            Metric::SystemNetworkTime => "system.network_time",
            Metric::SystemOmarchy => "system.omarchy",
            Metric::SystemProcesses => "system.processes",
            Metric::SystemRestartNeeded => "system.restart_needed",
            Metric::SystemTimezone => "system.timezone",
            Metric::SystemUpdateReminder => "system.update_reminder",
            Metric::SystemUptime => "system.uptime",
            Metric::TweaksCachePressure => "tweaks.cache_pressure",
            Metric::TweaksCrashReports => "tweaks.crash_reports",
            Metric::TweaksDirtyBackground => "tweaks.dirty_background",
            Metric::TweaksDirtyRatio => "tweaks.dirty_ratio",
            Metric::TweaksFileWatches => "tweaks.file_watches",
            Metric::TweaksSwappiness => "tweaks.swappiness",
            Metric::TweaksTrim => "tweaks.trim",
            Metric::WindowsAnimations => "windows.animations",
            Metric::WindowsBlur => "windows.blur",
            Metric::WindowsBlurSize => "windows.blur_size",
            Metric::WindowsBorder => "windows.border",
            Metric::WindowsCorners => "windows.corners",
            Metric::WindowsDimInactive => "windows.dim_inactive",
            Metric::WindowsGapsIn => "windows.gaps_in",
            Metric::WindowsGapsOut => "windows.gaps_out",
            Metric::WindowsInactiveOpacity => "windows.inactive_opacity",
            Metric::WindowsLayout => "windows.layout",
            Metric::WindowsNoGaps => "windows.no_gaps",
            Metric::WindowsRounding => "windows.rounding",
            Metric::WindowsShadow => "windows.shadow",
            Metric::WindowsSingleSquare => "windows.single_square",
            Metric::WindowsTransparency => "windows.transparency",
            Metric::WorkspacesBackAndForth => "workspaces.back_and_forth",
            Metric::WorkspacesLayouts => "workspaces.layouts",
            Metric::WorkspacesOpen => "workspaces.open",
            Metric::WorkspacesRules => "workspaces.rules",
            Metric::WorkspacesSwipe => "workspaces.swipe",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Metric::AccessibilityCursorSize => Kind::Level,
            Metric::AccessibilityHighContrast => Kind::Toggle,
            Metric::AccessibilityReduceMotion => Kind::Toggle,
            Metric::AccessibilityZoom => Kind::Level,
            Metric::AccountsFullName => Kind::Text,
            Metric::AccountsGitEmail => Kind::Text,
            Metric::AccountsGitName => Kind::Text,
            Metric::AccountsGroups => Kind::Text,
            Metric::AccountsPicture => Kind::Text,
            Metric::AccountsUser => Kind::Fact,
            Metric::AgentsInstalled => Kind::Table,
            Metric::AppearanceAccent => Kind::Choice,
            Metric::AppearanceColors => Kind::Table,
            Metric::AppearanceDark => Kind::Toggle,
            Metric::AppearanceFont => Kind::Choice,
            Metric::AppearanceIconSets => Kind::Table,
            Metric::AppearanceIcons => Kind::Choice,
            Metric::AppearanceTextSize => Kind::Level,
            Metric::AppearanceTheme => Kind::Choice,
            Metric::AppearanceThemes => Kind::Table,
            Metric::AppearanceWallpaper => Kind::Choice,
            Metric::AppearanceWallpaperIntros => Kind::Toggle,
            Metric::AppearanceWallpapers => Kind::Table,
            Metric::AppsInstalled => Kind::Table,
            Metric::AppsStartup => Kind::Table,
            Metric::AtmosChanges => Kind::Table,
            Metric::AtmosTrials => Kind::Table,
            Metric::AudioInput => Kind::Choice,
            Metric::AudioMicrophoneMuted => Kind::Toggle,
            Metric::AudioMicrophoneUse => Kind::Text,
            Metric::AudioMicrophoneVolume => Kind::Level,
            Metric::AudioMuted => Kind::Toggle,
            Metric::AudioOutput => Kind::Choice,
            Metric::AudioPrograms => Kind::Table,
            Metric::AudioVolume => Kind::Level,
            Metric::BarBackground => Kind::Choice,
            Metric::BarClock => Kind::Choice,
            Metric::BarClockSide => Kind::Choice,
            Metric::BarHeight => Kind::Level,
            Metric::BarPosition => Kind::Choice,
            Metric::BarVisible => Kind::Toggle,
            Metric::BarWeatherLocation => Kind::Text,
            Metric::BarWeatherUnits => Kind::Choice,
            Metric::BarWeekStart => Kind::Choice,
            Metric::BarWidgets => Kind::Table,
            Metric::BarWidth => Kind::Level,
            Metric::BatteryCharge => Kind::Timeseries,
            Metric::BatteryChargeLimit => Kind::Toggle,
            Metric::BatteryState => Kind::Text,
            Metric::BatteryTimeLeft => Kind::Level,
            Metric::BluetoothDevices => Kind::Table,
            Metric::BluetoothNearby => Kind::Table,
            Metric::BluetoothPowered => Kind::Toggle,
            Metric::CaptureRecording => Kind::Toggle,
            Metric::CaptureRecordingFolder => Kind::Text,
            Metric::CaptureRecordingFormat => Kind::Choice,
            Metric::CaptureRecordingSound => Kind::Choice,
            Metric::CaptureRecordingTime => Kind::Timeseries,
            Metric::CaptureRecordingWebcam => Kind::Choice,
            Metric::CaptureScreenshotFolder => Kind::Text,
            Metric::CaptureScreenshotFormat => Kind::Choice,
            Metric::CaptureWebcamUse => Kind::Text,
            Metric::CpuFrequency => Kind::Timeseries,
            Metric::CpuThreadUsage => Kind::Timeseries,
            Metric::CpuUsage => Kind::Timeseries,
            Metric::DefaultsAgent => Kind::Choice,
            Metric::DefaultsBrowser => Kind::Choice,
            Metric::DefaultsEditor => Kind::Choice,
            Metric::DefaultsTerminal => Kind::Choice,
            Metric::DiagnosticsCrashes => Kind::Table,
            Metric::DiagnosticsHardware => Kind::Table,
            Metric::DiagnosticsProblems => Kind::Table,
            Metric::DiskRead => Kind::Timeseries,
            Metric::DiskWritten => Kind::Timeseries,
            Metric::DisksDrives => Kind::Table,
            Metric::DisksMounted => Kind::Table,
            Metric::DisksTrash => Kind::Fact,
            Metric::DisplaysBrightness => Kind::Level,
            Metric::DisplaysConnected => Kind::Table,
            Metric::DisplaysLight => Kind::Table,
            Metric::DisplaysNightLight => Kind::Toggle,
            Metric::DisplaysNightLightSchedule => Kind::Choice,
            Metric::DisplaysNightLightTemperature => Kind::Level,
            Metric::DockApps => Kind::Text,
            Metric::DockBackground => Kind::Choice,
            Metric::DockPinned => Kind::Table,
            Metric::DockPosition => Kind::Choice,
            Metric::DockVisibility => Kind::Choice,
            Metric::DriversFirmware => Kind::Table,
            Metric::DriversMesa => Kind::Fact,
            Metric::EnvironmentVariables => Kind::Table,
            Metric::GpuMemoryUsed => Kind::Timeseries,
            Metric::GpuPower => Kind::Timeseries,
            Metric::GpuUsage => Kind::Timeseries,
            Metric::HardwareBios => Kind::Fact,
            Metric::HardwareForm => Kind::Fact,
            Metric::HardwareGraphics => Kind::Table,
            Metric::HardwareMainboard => Kind::Fact,
            Metric::HardwareMemory => Kind::Table,
            Metric::HardwareModel => Kind::Fact,
            Metric::HardwareProcessor => Kind::Fact,
            Metric::HardwareThreads => Kind::Fact,
            Metric::HistoryCollecting => Kind::Toggle,
            Metric::HooksScripts => Kind::Table,
            Metric::IdleDim => Kind::Level,
            Metric::IdleLock => Kind::Level,
            Metric::IdleScreensaver => Kind::Level,
            Metric::IdleScreensaverEnabled => Kind::Toggle,
            Metric::IdleScreensaverText => Kind::Text,
            Metric::IdleStayAwake => Kind::Toggle,
            Metric::IdleSuspend => Kind::Level,
            Metric::IdleSuspendInMenu => Kind::Toggle,
            Metric::InputAcceleration => Kind::Choice,
            Metric::InputCapsLock => Kind::Choice,
            Metric::InputCompose => Kind::Table,
            Metric::InputDevices => Kind::Table,
            Metric::InputDisableWhileTyping => Kind::Toggle,
            Metric::InputLayout => Kind::Choice,
            Metric::InputLeftHanded => Kind::Toggle,
            Metric::InputNaturalScroll => Kind::Toggle,
            Metric::InputNumlock => Kind::Toggle,
            Metric::InputRepeatDelay => Kind::Level,
            Metric::InputRepeatRate => Kind::Level,
            Metric::InputScrollFactor => Kind::Level,
            Metric::InputSensitivity => Kind::Level,
            Metric::InputTapToClick => Kind::Toggle,
            Metric::InputTouchpadNaturalScroll => Kind::Toggle,
            Metric::InputTouchpadScrollFactor => Kind::Level,
            Metric::KeysShortcuts => Kind::Table,
            Metric::MemorySwapTotal => Kind::Fact,
            Metric::MemorySwapUsed => Kind::Timeseries,
            Metric::MemoryTotal => Kind::Fact,
            Metric::MemoryUsage => Kind::Timeseries,
            Metric::MemoryUsed => Kind::Timeseries,
            Metric::NetworkAddress => Kind::Text,
            Metric::NetworkConnection => Kind::Text,
            Metric::NetworkDns => Kind::Choice,
            Metric::NetworkDnsServers => Kind::Text,
            Metric::NetworkGateway => Kind::Text,
            Metric::NetworkInterfaces => Kind::Table,
            Metric::NetworkListening => Kind::Table,
            Metric::NetworkReceived => Kind::Timeseries,
            Metric::NetworkSent => Kind::Timeseries,
            Metric::NetworkVpns => Kind::Table,
            Metric::NetworkWifi => Kind::Toggle,
            Metric::NetworkWifiName => Kind::Text,
            Metric::NetworkWifiNetworks => Kind::Table,
            Metric::NotificationsDoNotDisturb => Kind::Toggle,
            Metric::NotificationsReminders => Kind::Table,
            Metric::PowerFirmwareSettings => Kind::Fact,
            Metric::PowerHibernation => Kind::Fact,
            Metric::PowerHibernationSpace => Kind::Fact,
            Metric::PowerProfile => Kind::Choice,
            Metric::ProfilesSaved => Kind::Table,
            Metric::SecurityDriveEncryption => Kind::Fact,
            Metric::SecurityFingerprint => Kind::Text,
            Metric::SecurityFirewall => Kind::Toggle,
            Metric::SecurityKey => Kind::Text,
            Metric::SecurityPasswordlessDocker => Kind::Toggle,
            Metric::SecurityPasswordlessStart => Kind::Text,
            Metric::SecurityPasswordlessSudo => Kind::Toggle,
            Metric::SecuritySecureBoot => Kind::Fact,
            Metric::SecuritySshAgent => Kind::Toggle,
            Metric::SecuritySshCommand => Kind::Text,
            Metric::SecuritySshServer => Kind::Toggle,
            Metric::SecuritySshSignIn => Kind::Text,
            Metric::SensorsFans => Kind::Timeseries,
            Metric::SensorsLimits => Kind::Timeseries,
            Metric::SensorsTemperature => Kind::Timeseries,
            Metric::ServicesSystem => Kind::Table,
            Metric::ServicesUser => Kind::Table,
            Metric::SoftwarePackages => Kind::Table,
            Metric::SoftwareUpdates => Kind::Table,
            Metric::SystemAutomaticUpdates => Kind::Toggle,
            Metric::SystemChannel => Kind::Fact,
            Metric::SystemChannels => Kind::Table,
            Metric::SystemClock => Kind::Text,
            Metric::SystemFormats => Kind::Choice,
            Metric::SystemHostname => Kind::Text,
            Metric::SystemKernel => Kind::Fact,
            Metric::SystemLanguage => Kind::Choice,
            Metric::SystemLoad => Kind::Timeseries,
            Metric::SystemNetworkTime => Kind::Toggle,
            Metric::SystemOmarchy => Kind::Fact,
            Metric::SystemProcesses => Kind::Table,
            Metric::SystemRestartNeeded => Kind::Text,
            Metric::SystemTimezone => Kind::Choice,
            Metric::SystemUpdateReminder => Kind::Toggle,
            Metric::SystemUptime => Kind::Timeseries,
            Metric::TweaksCachePressure => Kind::Level,
            Metric::TweaksCrashReports => Kind::Toggle,
            Metric::TweaksDirtyBackground => Kind::Level,
            Metric::TweaksDirtyRatio => Kind::Level,
            Metric::TweaksFileWatches => Kind::Level,
            Metric::TweaksSwappiness => Kind::Level,
            Metric::TweaksTrim => Kind::Toggle,
            Metric::WindowsAnimations => Kind::Toggle,
            Metric::WindowsBlur => Kind::Toggle,
            Metric::WindowsBlurSize => Kind::Level,
            Metric::WindowsBorder => Kind::Level,
            Metric::WindowsCorners => Kind::Choice,
            Metric::WindowsDimInactive => Kind::Toggle,
            Metric::WindowsGapsIn => Kind::Level,
            Metric::WindowsGapsOut => Kind::Level,
            Metric::WindowsInactiveOpacity => Kind::Level,
            Metric::WindowsLayout => Kind::Choice,
            Metric::WindowsNoGaps => Kind::Toggle,
            Metric::WindowsRounding => Kind::Level,
            Metric::WindowsShadow => Kind::Toggle,
            Metric::WindowsSingleSquare => Kind::Toggle,
            Metric::WindowsTransparency => Kind::Choice,
            Metric::WorkspacesBackAndForth => Kind::Toggle,
            Metric::WorkspacesLayouts => Kind::Table,
            Metric::WorkspacesOpen => Kind::Table,
            Metric::WorkspacesRules => Kind::Table,
            Metric::WorkspacesSwipe => Kind::Toggle,
        }
    }

    /// Whether Atmos can change it.
    pub fn writable(self) -> bool {
        matches!(
            self,
            Metric::AccessibilityCursorSize
                | Metric::AccessibilityHighContrast
                | Metric::AccessibilityReduceMotion
                | Metric::AccessibilityZoom
                | Metric::AccountsFullName
                | Metric::AccountsGitEmail
                | Metric::AccountsGitName
                | Metric::AppearanceAccent
                | Metric::AppearanceDark
                | Metric::AppearanceFont
                | Metric::AppearanceIcons
                | Metric::AppearanceTextSize
                | Metric::AppearanceTheme
                | Metric::AppearanceWallpaper
                | Metric::AppearanceWallpaperIntros
                | Metric::AudioInput
                | Metric::AudioMicrophoneMuted
                | Metric::AudioMicrophoneVolume
                | Metric::AudioMuted
                | Metric::AudioOutput
                | Metric::AudioVolume
                | Metric::BarBackground
                | Metric::BarClock
                | Metric::BarClockSide
                | Metric::BarHeight
                | Metric::BarPosition
                | Metric::BarVisible
                | Metric::BarWeatherLocation
                | Metric::BarWeatherUnits
                | Metric::BarWeekStart
                | Metric::BarWidth
                | Metric::BatteryChargeLimit
                | Metric::BluetoothPowered
                | Metric::CaptureRecordingFolder
                | Metric::CaptureRecordingFormat
                | Metric::CaptureRecordingSound
                | Metric::CaptureRecordingWebcam
                | Metric::CaptureScreenshotFolder
                | Metric::CaptureScreenshotFormat
                | Metric::DefaultsAgent
                | Metric::DefaultsBrowser
                | Metric::DefaultsEditor
                | Metric::DefaultsTerminal
                | Metric::DisplaysBrightness
                | Metric::DisplaysNightLight
                | Metric::DisplaysNightLightSchedule
                | Metric::DisplaysNightLightTemperature
                | Metric::DockApps
                | Metric::DockBackground
                | Metric::DockPosition
                | Metric::DockVisibility
                | Metric::IdleDim
                | Metric::IdleLock
                | Metric::IdleScreensaver
                | Metric::IdleScreensaverEnabled
                | Metric::IdleStayAwake
                | Metric::IdleSuspend
                | Metric::IdleSuspendInMenu
                | Metric::InputAcceleration
                | Metric::InputCapsLock
                | Metric::InputDisableWhileTyping
                | Metric::InputLayout
                | Metric::InputLeftHanded
                | Metric::InputNaturalScroll
                | Metric::InputNumlock
                | Metric::InputRepeatDelay
                | Metric::InputRepeatRate
                | Metric::InputScrollFactor
                | Metric::InputSensitivity
                | Metric::InputTapToClick
                | Metric::InputTouchpadNaturalScroll
                | Metric::InputTouchpadScrollFactor
                | Metric::NetworkDns
                | Metric::NetworkWifi
                | Metric::NotificationsDoNotDisturb
                | Metric::PowerProfile
                | Metric::SecurityFirewall
                | Metric::SecuritySshAgent
                | Metric::SecuritySshServer
                | Metric::SystemAutomaticUpdates
                | Metric::SystemFormats
                | Metric::SystemHostname
                | Metric::SystemLanguage
                | Metric::SystemNetworkTime
                | Metric::SystemTimezone
                | Metric::SystemUpdateReminder
                | Metric::TweaksCachePressure
                | Metric::TweaksCrashReports
                | Metric::TweaksDirtyBackground
                | Metric::TweaksDirtyRatio
                | Metric::TweaksFileWatches
                | Metric::TweaksSwappiness
                | Metric::TweaksTrim
                | Metric::WindowsAnimations
                | Metric::WindowsBlur
                | Metric::WindowsBlurSize
                | Metric::WindowsBorder
                | Metric::WindowsCorners
                | Metric::WindowsDimInactive
                | Metric::WindowsGapsIn
                | Metric::WindowsGapsOut
                | Metric::WindowsInactiveOpacity
                | Metric::WindowsLayout
                | Metric::WindowsNoGaps
                | Metric::WindowsShadow
                | Metric::WindowsSingleSquare
                | Metric::WindowsTransparency
                | Metric::WorkspacesBackAndForth
                | Metric::WorkspacesSwipe
        )
    }

    /// Whether a change to it is taken back unless somebody keeps it.
    pub fn on_trial(self) -> bool {
        matches!(
            self,
            Metric::InputLayout
                | Metric::InputLeftHanded
        )
    }

    /// What its numbers are measured in.
    pub fn unit(self) -> Option<Unit> {
        match self {
            Metric::AccessibilityCursorSize => Some(Unit::Pixels),
            Metric::AccessibilityZoom => Some(Unit::Factor),
            Metric::AppearanceTextSize => Some(Unit::Pixels),
            Metric::AudioMicrophoneVolume => Some(Unit::Percent),
            Metric::AudioVolume => Some(Unit::Percent),
            Metric::BarHeight => Some(Unit::Pixels),
            Metric::BarWidth => Some(Unit::Pixels),
            Metric::BatteryCharge => Some(Unit::Percent),
            Metric::BatteryTimeLeft => Some(Unit::Seconds),
            Metric::CaptureRecordingTime => Some(Unit::Seconds),
            Metric::CpuFrequency => Some(Unit::Hertz),
            Metric::CpuThreadUsage => Some(Unit::Percent),
            Metric::CpuUsage => Some(Unit::Percent),
            Metric::DiskRead => Some(Unit::BytesPerSecond),
            Metric::DiskWritten => Some(Unit::BytesPerSecond),
            Metric::DisplaysBrightness => Some(Unit::Percent),
            Metric::DisplaysNightLightTemperature => Some(Unit::Kelvin),
            Metric::GpuMemoryUsed => Some(Unit::Bytes),
            Metric::GpuPower => Some(Unit::Watts),
            Metric::GpuUsage => Some(Unit::Percent),
            Metric::IdleDim => Some(Unit::Seconds),
            Metric::IdleLock => Some(Unit::Seconds),
            Metric::IdleScreensaver => Some(Unit::Seconds),
            Metric::IdleSuspend => Some(Unit::Seconds),
            Metric::InputRepeatDelay => Some(Unit::Milliseconds),
            Metric::InputRepeatRate => Some(Unit::PerSecond),
            Metric::InputScrollFactor => Some(Unit::Factor),
            Metric::InputSensitivity => Some(Unit::Factor),
            Metric::InputTouchpadScrollFactor => Some(Unit::Factor),
            Metric::MemorySwapUsed => Some(Unit::Bytes),
            Metric::MemoryUsage => Some(Unit::Percent),
            Metric::MemoryUsed => Some(Unit::Bytes),
            Metric::NetworkReceived => Some(Unit::BytesPerSecond),
            Metric::NetworkSent => Some(Unit::BytesPerSecond),
            Metric::SensorsFans => Some(Unit::Rpm),
            Metric::SensorsLimits => Some(Unit::Celsius),
            Metric::SensorsTemperature => Some(Unit::Celsius),
            Metric::SystemLoad => Some(Unit::Factor),
            Metric::SystemUptime => Some(Unit::Seconds),
            Metric::TweaksCachePressure => Some(Unit::Count),
            Metric::TweaksDirtyBackground => Some(Unit::Percent),
            Metric::TweaksDirtyRatio => Some(Unit::Percent),
            Metric::TweaksFileWatches => Some(Unit::Count),
            Metric::TweaksSwappiness => Some(Unit::Count),
            Metric::WindowsBlurSize => Some(Unit::Pixels),
            Metric::WindowsBorder => Some(Unit::Pixels),
            Metric::WindowsGapsIn => Some(Unit::Pixels),
            Metric::WindowsGapsOut => Some(Unit::Pixels),
            Metric::WindowsInactiveOpacity => Some(Unit::Factor),
            Metric::WindowsRounding => Some(Unit::Pixels),
            _ => None,
        }
    }

    /// How often atmosd reads it while a window watches, unless something else says when.
    pub fn every(self) -> Option<Duration> {
        match self {
            Metric::AccessibilityZoom => Some(Duration::from_millis(2000)),
            Metric::AccountsFullName => Some(Duration::from_millis(5000)),
            Metric::AccountsGroups => Some(Duration::from_millis(60000)),
            Metric::AccountsPicture => Some(Duration::from_millis(5000)),
            Metric::AgentsInstalled => Some(Duration::from_millis(10000)),
            Metric::AppearanceThemes => Some(Duration::from_millis(60000)),
            Metric::AppearanceWallpaper => Some(Duration::from_millis(2000)),
            Metric::AppearanceWallpapers => Some(Duration::from_millis(2000)),
            Metric::AppsInstalled => Some(Duration::from_millis(10000)),
            Metric::AppsStartup => Some(Duration::from_millis(5000)),
            Metric::BatteryCharge => Some(Duration::from_millis(30000)),
            Metric::BatteryChargeLimit => Some(Duration::from_millis(30000)),
            Metric::CaptureRecording => Some(Duration::from_millis(2000)),
            Metric::CaptureRecordingFolder => Some(Duration::from_millis(2000)),
            Metric::CaptureRecordingFormat => Some(Duration::from_millis(2000)),
            Metric::CaptureRecordingSound => Some(Duration::from_millis(2000)),
            Metric::CaptureRecordingTime => Some(Duration::from_millis(1000)),
            Metric::CaptureRecordingWebcam => Some(Duration::from_millis(2000)),
            Metric::CaptureScreenshotFolder => Some(Duration::from_millis(2000)),
            Metric::CaptureScreenshotFormat => Some(Duration::from_millis(2000)),
            Metric::CaptureWebcamUse => Some(Duration::from_millis(2000)),
            Metric::CpuFrequency => Some(Duration::from_millis(2000)),
            Metric::CpuThreadUsage => Some(Duration::from_millis(1000)),
            Metric::CpuUsage => Some(Duration::from_millis(1000)),
            Metric::DiagnosticsCrashes => Some(Duration::from_millis(15000)),
            Metric::DiagnosticsHardware => Some(Duration::from_millis(60000)),
            Metric::DiagnosticsProblems => Some(Duration::from_millis(15000)),
            Metric::DiskRead => Some(Duration::from_millis(2000)),
            Metric::DiskWritten => Some(Duration::from_millis(2000)),
            Metric::DisksDrives => Some(Duration::from_millis(10000)),
            Metric::DisksMounted => Some(Duration::from_millis(10000)),
            Metric::DisplaysBrightness => Some(Duration::from_millis(15000)),
            Metric::DisplaysConnected => Some(Duration::from_millis(2000)),
            Metric::DisplaysLight => Some(Duration::from_millis(15000)),
            Metric::DisplaysNightLight => Some(Duration::from_millis(2000)),
            Metric::DisplaysNightLightTemperature => Some(Duration::from_millis(2000)),
            Metric::DriversFirmware => Some(Duration::from_millis(21600000)),
            Metric::EnvironmentVariables => Some(Duration::from_millis(5000)),
            Metric::GpuMemoryUsed => Some(Duration::from_millis(2000)),
            Metric::GpuPower => Some(Duration::from_millis(2000)),
            Metric::GpuUsage => Some(Duration::from_millis(2000)),
            Metric::HardwareGraphics => Some(Duration::from_millis(3600000)),
            Metric::HardwareMemory => Some(Duration::from_millis(3600000)),
            Metric::HooksScripts => Some(Duration::from_millis(5000)),
            Metric::IdleDim => Some(Duration::from_millis(2000)),
            Metric::IdleSuspend => Some(Duration::from_millis(2000)),
            Metric::InputAcceleration => Some(Duration::from_millis(2000)),
            Metric::InputCapsLock => Some(Duration::from_millis(2000)),
            Metric::InputDevices => Some(Duration::from_millis(5000)),
            Metric::InputDisableWhileTyping => Some(Duration::from_millis(2000)),
            Metric::InputLayout => Some(Duration::from_millis(2000)),
            Metric::InputLeftHanded => Some(Duration::from_millis(2000)),
            Metric::InputNaturalScroll => Some(Duration::from_millis(2000)),
            Metric::InputNumlock => Some(Duration::from_millis(2000)),
            Metric::InputRepeatDelay => Some(Duration::from_millis(2000)),
            Metric::InputRepeatRate => Some(Duration::from_millis(2000)),
            Metric::InputScrollFactor => Some(Duration::from_millis(2000)),
            Metric::InputSensitivity => Some(Duration::from_millis(2000)),
            Metric::InputTapToClick => Some(Duration::from_millis(2000)),
            Metric::InputTouchpadNaturalScroll => Some(Duration::from_millis(2000)),
            Metric::InputTouchpadScrollFactor => Some(Duration::from_millis(2000)),
            Metric::KeysShortcuts => Some(Duration::from_millis(5000)),
            Metric::MemorySwapUsed => Some(Duration::from_millis(2000)),
            Metric::MemoryUsage => Some(Duration::from_millis(2000)),
            Metric::MemoryUsed => Some(Duration::from_millis(2000)),
            Metric::NetworkDns => Some(Duration::from_millis(5000)),
            Metric::NetworkDnsServers => Some(Duration::from_millis(5000)),
            Metric::NetworkListening => Some(Duration::from_millis(5000)),
            Metric::NetworkReceived => Some(Duration::from_millis(2000)),
            Metric::NetworkSent => Some(Duration::from_millis(2000)),
            Metric::NetworkVpns => Some(Duration::from_millis(5000)),
            Metric::NetworkWifiNetworks => Some(Duration::from_millis(5000)),
            Metric::NotificationsReminders => Some(Duration::from_millis(5000)),
            Metric::ProfilesSaved => Some(Duration::from_millis(5000)),
            Metric::SecurityFingerprint => Some(Duration::from_millis(60000)),
            Metric::SecurityFirewall => Some(Duration::from_millis(5000)),
            Metric::SecurityKey => Some(Duration::from_millis(60000)),
            Metric::SecurityPasswordlessDocker => Some(Duration::from_millis(2000)),
            Metric::SecurityPasswordlessStart => Some(Duration::from_millis(10000)),
            Metric::SecurityPasswordlessSudo => Some(Duration::from_millis(2000)),
            Metric::SecuritySshAgent => Some(Duration::from_millis(5000)),
            Metric::SecuritySshCommand => Some(Duration::from_millis(5000)),
            Metric::SecuritySshServer => Some(Duration::from_millis(5000)),
            Metric::SecuritySshSignIn => Some(Duration::from_millis(5000)),
            Metric::SensorsFans => Some(Duration::from_millis(2000)),
            Metric::SensorsLimits => Some(Duration::from_millis(60000)),
            Metric::SensorsTemperature => Some(Duration::from_millis(2000)),
            Metric::ServicesSystem => Some(Duration::from_millis(5000)),
            Metric::ServicesUser => Some(Duration::from_millis(5000)),
            Metric::SoftwarePackages => Some(Duration::from_millis(60000)),
            Metric::SoftwareUpdates => Some(Duration::from_millis(3600000)),
            Metric::SystemAutomaticUpdates => Some(Duration::from_millis(5000)),
            Metric::SystemChannels => Some(Duration::from_millis(10000)),
            Metric::SystemClock => Some(Duration::from_millis(5000)),
            Metric::SystemFormats => Some(Duration::from_millis(5000)),
            Metric::SystemHostname => Some(Duration::from_millis(5000)),
            Metric::SystemLanguage => Some(Duration::from_millis(5000)),
            Metric::SystemLoad => Some(Duration::from_millis(5000)),
            Metric::SystemNetworkTime => Some(Duration::from_millis(5000)),
            Metric::SystemProcesses => Some(Duration::from_millis(3000)),
            Metric::SystemRestartNeeded => Some(Duration::from_millis(60000)),
            Metric::SystemTimezone => Some(Duration::from_millis(5000)),
            Metric::SystemUpdateReminder => Some(Duration::from_millis(5000)),
            Metric::SystemUptime => Some(Duration::from_millis(10000)),
            Metric::TweaksCachePressure => Some(Duration::from_millis(5000)),
            Metric::TweaksCrashReports => Some(Duration::from_millis(5000)),
            Metric::TweaksDirtyBackground => Some(Duration::from_millis(5000)),
            Metric::TweaksDirtyRatio => Some(Duration::from_millis(5000)),
            Metric::TweaksFileWatches => Some(Duration::from_millis(5000)),
            Metric::TweaksSwappiness => Some(Duration::from_millis(5000)),
            Metric::TweaksTrim => Some(Duration::from_millis(5000)),
            Metric::WindowsAnimations => Some(Duration::from_millis(2000)),
            Metric::WindowsBlur => Some(Duration::from_millis(2000)),
            Metric::WindowsBlurSize => Some(Duration::from_millis(2000)),
            Metric::WindowsBorder => Some(Duration::from_millis(2000)),
            Metric::WindowsCorners => Some(Duration::from_millis(2000)),
            Metric::WindowsDimInactive => Some(Duration::from_millis(2000)),
            Metric::WindowsGapsIn => Some(Duration::from_millis(2000)),
            Metric::WindowsGapsOut => Some(Duration::from_millis(2000)),
            Metric::WindowsInactiveOpacity => Some(Duration::from_millis(2000)),
            Metric::WindowsLayout => Some(Duration::from_millis(2000)),
            Metric::WindowsRounding => Some(Duration::from_millis(2000)),
            Metric::WindowsShadow => Some(Duration::from_millis(2000)),
            Metric::WindowsSingleSquare => Some(Duration::from_millis(2000)),
            Metric::WorkspacesBackAndForth => Some(Duration::from_millis(2000)),
            Metric::WorkspacesOpen => Some(Duration::from_millis(2000)),
            Metric::WorkspacesRules => Some(Duration::from_millis(2000)),
            Metric::WorkspacesSwipe => Some(Duration::from_millis(2000)),
            _ => None,
        }
    }

    /// The lowest and highest value of a level, and how finely it is set.
    pub fn range(self) -> Option<(f64, f64, f64)> {
        match self {
            Metric::AccessibilityCursorSize => Some((16.0, 96.0, 8.0)),
            Metric::AccessibilityZoom => Some((1.0, 5.0, 0.25)),
            Metric::AppearanceTextSize => Some((9.0, 20.0, 1.0)),
            Metric::AudioMicrophoneVolume => Some((0.0, 100.0, 1.0)),
            Metric::AudioVolume => Some((0.0, 100.0, 1.0)),
            Metric::BarHeight => Some((20.0, 48.0, 1.0)),
            Metric::BarWidth => Some((20.0, 48.0, 1.0)),
            Metric::BatteryTimeLeft => Some((0.0, 86400.0, 1.0)),
            Metric::DisplaysBrightness => Some((1.0, 100.0, 1.0)),
            Metric::DisplaysNightLightTemperature => Some((2500.0, 5900.0, 100.0)),
            Metric::IdleDim => Some((0.0, 3600.0, 30.0)),
            Metric::IdleLock => Some((0.0, 3600.0, 30.0)),
            Metric::IdleScreensaver => Some((0.0, 3600.0, 30.0)),
            Metric::IdleSuspend => Some((0.0, 7200.0, 60.0)),
            Metric::InputRepeatDelay => Some((150.0, 1000.0, 10.0)),
            Metric::InputRepeatRate => Some((10.0, 100.0, 1.0)),
            Metric::InputScrollFactor => Some((0.1, 3.0, 0.1)),
            Metric::InputSensitivity => Some((-1.0, 1.0, 0.05)),
            Metric::InputTouchpadScrollFactor => Some((0.1, 3.0, 0.1)),
            Metric::TweaksCachePressure => Some((10.0, 500.0, 10.0)),
            Metric::TweaksDirtyBackground => Some((1.0, 50.0, 1.0)),
            Metric::TweaksDirtyRatio => Some((1.0, 80.0, 1.0)),
            Metric::TweaksFileWatches => Some((65536.0, 2097152.0, 65536.0)),
            Metric::TweaksSwappiness => Some((0.0, 200.0, 5.0)),
            Metric::WindowsBlurSize => Some((1.0, 20.0, 1.0)),
            Metric::WindowsBorder => Some((0.0, 10.0, 1.0)),
            Metric::WindowsGapsIn => Some((0.0, 40.0, 1.0)),
            Metric::WindowsGapsOut => Some((0.0, 60.0, 1.0)),
            Metric::WindowsInactiveOpacity => Some((0.5, 1.0, 0.05)),
            Metric::WindowsRounding => Some((0.0, 100.0, 1.0)),
            _ => None,
        }
    }

    /// What a choice offers when that is always the same. Others come with the reading.
    pub fn options(self) -> Option<&'static [&'static str]> {
        match self {
            Metric::AppearanceAccent => Some(&["blue", "teal", "green", "yellow", "orange", "red", "pink", "purple", "slate"]),
            Metric::BarBackground => Some(&["none", "glassy", "opaque"]),
            Metric::BarPosition => Some(&["top", "bottom", "left", "right"]),
            Metric::BarWeatherUnits => Some(&["automatic", "metric", "imperial"]),
            Metric::BarWeekStart => Some(&["automatic", "monday", "saturday", "sunday"]),
            Metric::CaptureRecordingFormat => Some(&["mp4", "mkv", "webm", "gif"]),
            Metric::CaptureRecordingSound => Some(&["none", "desktop", "microphone", "both"]),
            Metric::CaptureRecordingWebcam => Some(&["none", "small", "medium", "large"]),
            Metric::CaptureScreenshotFormat => Some(&["png", "jpg", "webp"]),
            Metric::DockBackground => Some(&["auto", "none", "glassy"]),
            Metric::DockPosition => Some(&["top", "bottom", "left", "right"]),
            Metric::DockVisibility => Some(&["always", "first-app", "hidden", "off"]),
            Metric::InputAcceleration => Some(&["default", "flat", "adaptive"]),
            Metric::InputCapsLock => Some(&["omarchy", "caps", "escape", "ctrl"]),
            Metric::PowerProfile => Some(&["power-saver", "balanced", "performance"]),
            Metric::WindowsCorners => Some(&["theme", "sharp", "rounded"]),
            Metric::WindowsLayout => Some(&["dwindle", "scrolling", "floating"]),
            Metric::WindowsTransparency => Some(&["opaque", "transparent", "glassy"]),
            _ => None,
        }
    }

    /// How far back its history goes.
    pub fn recorded(self) -> Option<Duration> {
        match self {
            Metric::BatteryCharge => Some(Duration::from_secs(5184000)),
            Metric::CpuThreadUsage => Some(Duration::from_secs(2592000)),
            Metric::CpuUsage => Some(Duration::from_secs(2592000)),
            Metric::DiskRead => Some(Duration::from_secs(2592000)),
            Metric::DiskWritten => Some(Duration::from_secs(2592000)),
            Metric::GpuPower => Some(Duration::from_secs(2592000)),
            Metric::GpuUsage => Some(Duration::from_secs(2592000)),
            Metric::MemoryUsage => Some(Duration::from_secs(2592000)),
            Metric::NetworkReceived => Some(Duration::from_secs(2592000)),
            Metric::NetworkSent => Some(Duration::from_secs(2592000)),
            Metric::SensorsFans => Some(Duration::from_secs(2592000)),
            Metric::SensorsTemperature => Some(Duration::from_secs(2592000)),
            Metric::SystemLoad => Some(Duration::from_secs(2592000)),
            _ => None,
        }
    }
}

/// Something to do that has no value of its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Action {
    AccountsPassword,
    AccountsSetPicture,
    AgentsConnect,
    AppearanceAddIconSet,
    AppearanceAddTheme,
    AppearanceAddWallpaper,
    AppearanceBrowseThemes,
    AppearanceRemoveIconSet,
    AppearanceRemoveTheme,
    AppearanceRemoveWallpaper,
    AppearanceUpdateIconSets,
    AppearanceUpdateThemes,
    AppsAddTerminal,
    AppsAddWeb,
    AppsOpen,
    AppsSetStartup,
    AppsUninstall,
    AtmosReset,
    AudioMuteProgram,
    AudioRestart,
    AudioSetProgramVolume,
    AudioTest,
    AudioTestMicrophone,
    BarAddPlugin,
    BarRemovePlugin,
    BarRestart,
    BarSetWidget,
    BarUpdatePlugins,
    BluetoothConnect,
    BluetoothDisconnect,
    BluetoothForget,
    BluetoothPair,
    BluetoothScan,
    CaptureColor,
    CaptureOpenFolder,
    CaptureQr,
    CaptureRecord,
    CaptureScreenshot,
    CaptureShowClipboard,
    CaptureStop,
    CaptureText,
    DiagnosticsCopy,
    DiagnosticsDiagnoseCrash,
    DiagnosticsEdit,
    DiagnosticsNotifyCrashes,
    DiagnosticsSave,
    DisksEject,
    DisksEmptyTrash,
    DisksShowUsage,
    DisksSpeedTest,
    DisplaysArrange,
    DisplaysIdentify,
    DisplaysSetBrightness,
    DisplaysSetMode,
    DisplaysSetRotation,
    DisplaysSetScale,
    DockMove,
    DockPin,
    DockUnpin,
    DriversUpdateFirmware,
    EnvironmentEdit,
    EnvironmentRemove,
    EnvironmentSet,
    HooksAdd,
    HooksEdit,
    HooksOpenFolder,
    HooksRemove,
    HooksSet,
    IdleDrawScreensaver,
    IdleEditScreensaver,
    IdleRestoreScreensaver,
    IdleShowScreensaver,
    InputAddCompose,
    InputChangeCompose,
    InputRemoveCompose,
    KeysAddShortcut,
    KeysChangeShortcut,
    KeysRemoveShortcut,
    NetworkSpeedTest,
    NetworkVpn,
    NetworkWifiForget,
    NetworkWifiJoin,
    NetworkWifiLeave,
    NetworkWifiScan,
    NetworkWifiShare,
    NotificationsAddReminder,
    NotificationsCancelReminder,
    NotificationsClear,
    NotificationsShowRecent,
    NotificationsTest,
    OmafileSave,
    OmafileUse,
    PowerFirmware,
    PowerHibernate,
    PowerLock,
    PowerLogOut,
    PowerRemoveHibernation,
    PowerRestart,
    PowerSetUpHibernation,
    PowerShutDown,
    PowerSuspend,
    ProfilesRemove,
    ProfilesRestore,
    ProfilesSave,
    ProfilesUpdate,
    ProfilesUse,
    SecurityAllowDocker,
    SecurityAllowPasswordlessStart,
    SecurityPasswordlessMinutes,
    SecurityRemoveFingerprint,
    SecurityRemoveKey,
    SecurityRestrictDocker,
    SecuritySetUpFingerprint,
    SecuritySetUpKey,
    SecuritySetUpSsh,
    SecurityStopPasswordlessStart,
    ServicesDisable,
    ServicesEnable,
    ServicesLog,
    ServicesRestart,
    ServicesStart,
    ServicesStop,
    SoftwareAdd,
    SoftwareCheckUpdates,
    SoftwareRemove,
    SystemBootColors,
    SystemEndProcess,
    SystemKillProcess,
    SystemRestoreSnapshot,
    SystemSetChannel,
    SystemSnapshot,
    SystemSynchronizeClock,
    SystemUpdate,
    WorkspacesAssign,
    WorkspacesRelease,
    WorkspacesSetLayout,
}

impl Action {
    pub const ALL: &'static [Action] = &[
        Action::AccountsPassword,
        Action::AccountsSetPicture,
        Action::AgentsConnect,
        Action::AppearanceAddIconSet,
        Action::AppearanceAddTheme,
        Action::AppearanceAddWallpaper,
        Action::AppearanceBrowseThemes,
        Action::AppearanceRemoveIconSet,
        Action::AppearanceRemoveTheme,
        Action::AppearanceRemoveWallpaper,
        Action::AppearanceUpdateIconSets,
        Action::AppearanceUpdateThemes,
        Action::AppsAddTerminal,
        Action::AppsAddWeb,
        Action::AppsOpen,
        Action::AppsSetStartup,
        Action::AppsUninstall,
        Action::AtmosReset,
        Action::AudioMuteProgram,
        Action::AudioRestart,
        Action::AudioSetProgramVolume,
        Action::AudioTest,
        Action::AudioTestMicrophone,
        Action::BarAddPlugin,
        Action::BarRemovePlugin,
        Action::BarRestart,
        Action::BarSetWidget,
        Action::BarUpdatePlugins,
        Action::BluetoothConnect,
        Action::BluetoothDisconnect,
        Action::BluetoothForget,
        Action::BluetoothPair,
        Action::BluetoothScan,
        Action::CaptureColor,
        Action::CaptureOpenFolder,
        Action::CaptureQr,
        Action::CaptureRecord,
        Action::CaptureScreenshot,
        Action::CaptureShowClipboard,
        Action::CaptureStop,
        Action::CaptureText,
        Action::DiagnosticsCopy,
        Action::DiagnosticsDiagnoseCrash,
        Action::DiagnosticsEdit,
        Action::DiagnosticsNotifyCrashes,
        Action::DiagnosticsSave,
        Action::DisksEject,
        Action::DisksEmptyTrash,
        Action::DisksShowUsage,
        Action::DisksSpeedTest,
        Action::DisplaysArrange,
        Action::DisplaysIdentify,
        Action::DisplaysSetBrightness,
        Action::DisplaysSetMode,
        Action::DisplaysSetRotation,
        Action::DisplaysSetScale,
        Action::DockMove,
        Action::DockPin,
        Action::DockUnpin,
        Action::DriversUpdateFirmware,
        Action::EnvironmentEdit,
        Action::EnvironmentRemove,
        Action::EnvironmentSet,
        Action::HooksAdd,
        Action::HooksEdit,
        Action::HooksOpenFolder,
        Action::HooksRemove,
        Action::HooksSet,
        Action::IdleDrawScreensaver,
        Action::IdleEditScreensaver,
        Action::IdleRestoreScreensaver,
        Action::IdleShowScreensaver,
        Action::InputAddCompose,
        Action::InputChangeCompose,
        Action::InputRemoveCompose,
        Action::KeysAddShortcut,
        Action::KeysChangeShortcut,
        Action::KeysRemoveShortcut,
        Action::NetworkSpeedTest,
        Action::NetworkVpn,
        Action::NetworkWifiForget,
        Action::NetworkWifiJoin,
        Action::NetworkWifiLeave,
        Action::NetworkWifiScan,
        Action::NetworkWifiShare,
        Action::NotificationsAddReminder,
        Action::NotificationsCancelReminder,
        Action::NotificationsClear,
        Action::NotificationsShowRecent,
        Action::NotificationsTest,
        Action::OmafileSave,
        Action::OmafileUse,
        Action::PowerFirmware,
        Action::PowerHibernate,
        Action::PowerLock,
        Action::PowerLogOut,
        Action::PowerRemoveHibernation,
        Action::PowerRestart,
        Action::PowerSetUpHibernation,
        Action::PowerShutDown,
        Action::PowerSuspend,
        Action::ProfilesRemove,
        Action::ProfilesRestore,
        Action::ProfilesSave,
        Action::ProfilesUpdate,
        Action::ProfilesUse,
        Action::SecurityAllowDocker,
        Action::SecurityAllowPasswordlessStart,
        Action::SecurityPasswordlessMinutes,
        Action::SecurityRemoveFingerprint,
        Action::SecurityRemoveKey,
        Action::SecurityRestrictDocker,
        Action::SecuritySetUpFingerprint,
        Action::SecuritySetUpKey,
        Action::SecuritySetUpSsh,
        Action::SecurityStopPasswordlessStart,
        Action::ServicesDisable,
        Action::ServicesEnable,
        Action::ServicesLog,
        Action::ServicesRestart,
        Action::ServicesStart,
        Action::ServicesStop,
        Action::SoftwareAdd,
        Action::SoftwareCheckUpdates,
        Action::SoftwareRemove,
        Action::SystemBootColors,
        Action::SystemEndProcess,
        Action::SystemKillProcess,
        Action::SystemRestoreSnapshot,
        Action::SystemSetChannel,
        Action::SystemSnapshot,
        Action::SystemSynchronizeClock,
        Action::SystemUpdate,
        Action::WorkspacesAssign,
        Action::WorkspacesRelease,
        Action::WorkspacesSetLayout,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::AccountsPassword => "accounts.password",
            Action::AccountsSetPicture => "accounts.set_picture",
            Action::AgentsConnect => "agents.connect",
            Action::AppearanceAddIconSet => "appearance.add_icon_set",
            Action::AppearanceAddTheme => "appearance.add_theme",
            Action::AppearanceAddWallpaper => "appearance.add_wallpaper",
            Action::AppearanceBrowseThemes => "appearance.browse_themes",
            Action::AppearanceRemoveIconSet => "appearance.remove_icon_set",
            Action::AppearanceRemoveTheme => "appearance.remove_theme",
            Action::AppearanceRemoveWallpaper => "appearance.remove_wallpaper",
            Action::AppearanceUpdateIconSets => "appearance.update_icon_sets",
            Action::AppearanceUpdateThemes => "appearance.update_themes",
            Action::AppsAddTerminal => "apps.add_terminal",
            Action::AppsAddWeb => "apps.add_web",
            Action::AppsOpen => "apps.open",
            Action::AppsSetStartup => "apps.set_startup",
            Action::AppsUninstall => "apps.uninstall",
            Action::AtmosReset => "atmos.reset",
            Action::AudioMuteProgram => "audio.mute_program",
            Action::AudioRestart => "audio.restart",
            Action::AudioSetProgramVolume => "audio.set_program_volume",
            Action::AudioTest => "audio.test",
            Action::AudioTestMicrophone => "audio.test_microphone",
            Action::BarAddPlugin => "bar.add_plugin",
            Action::BarRemovePlugin => "bar.remove_plugin",
            Action::BarRestart => "bar.restart",
            Action::BarSetWidget => "bar.set_widget",
            Action::BarUpdatePlugins => "bar.update_plugins",
            Action::BluetoothConnect => "bluetooth.connect",
            Action::BluetoothDisconnect => "bluetooth.disconnect",
            Action::BluetoothForget => "bluetooth.forget",
            Action::BluetoothPair => "bluetooth.pair",
            Action::BluetoothScan => "bluetooth.scan",
            Action::CaptureColor => "capture.color",
            Action::CaptureOpenFolder => "capture.open_folder",
            Action::CaptureQr => "capture.qr",
            Action::CaptureRecord => "capture.record",
            Action::CaptureScreenshot => "capture.screenshot",
            Action::CaptureShowClipboard => "capture.show_clipboard",
            Action::CaptureStop => "capture.stop",
            Action::CaptureText => "capture.text",
            Action::DiagnosticsCopy => "diagnostics.copy",
            Action::DiagnosticsDiagnoseCrash => "diagnostics.diagnose_crash",
            Action::DiagnosticsEdit => "diagnostics.edit",
            Action::DiagnosticsNotifyCrashes => "diagnostics.notify_crashes",
            Action::DiagnosticsSave => "diagnostics.save",
            Action::DisksEject => "disks.eject",
            Action::DisksEmptyTrash => "disks.empty_trash",
            Action::DisksShowUsage => "disks.show_usage",
            Action::DisksSpeedTest => "disks.speed_test",
            Action::DisplaysArrange => "displays.arrange",
            Action::DisplaysIdentify => "displays.identify",
            Action::DisplaysSetBrightness => "displays.set_brightness",
            Action::DisplaysSetMode => "displays.set_mode",
            Action::DisplaysSetRotation => "displays.set_rotation",
            Action::DisplaysSetScale => "displays.set_scale",
            Action::DockMove => "dock.move",
            Action::DockPin => "dock.pin",
            Action::DockUnpin => "dock.unpin",
            Action::DriversUpdateFirmware => "drivers.update_firmware",
            Action::EnvironmentEdit => "environment.edit",
            Action::EnvironmentRemove => "environment.remove",
            Action::EnvironmentSet => "environment.set",
            Action::HooksAdd => "hooks.add",
            Action::HooksEdit => "hooks.edit",
            Action::HooksOpenFolder => "hooks.open_folder",
            Action::HooksRemove => "hooks.remove",
            Action::HooksSet => "hooks.set",
            Action::IdleDrawScreensaver => "idle.draw_screensaver",
            Action::IdleEditScreensaver => "idle.edit_screensaver",
            Action::IdleRestoreScreensaver => "idle.restore_screensaver",
            Action::IdleShowScreensaver => "idle.show_screensaver",
            Action::InputAddCompose => "input.add_compose",
            Action::InputChangeCompose => "input.change_compose",
            Action::InputRemoveCompose => "input.remove_compose",
            Action::KeysAddShortcut => "keys.add_shortcut",
            Action::KeysChangeShortcut => "keys.change_shortcut",
            Action::KeysRemoveShortcut => "keys.remove_shortcut",
            Action::NetworkSpeedTest => "network.speed_test",
            Action::NetworkVpn => "network.vpn",
            Action::NetworkWifiForget => "network.wifi_forget",
            Action::NetworkWifiJoin => "network.wifi_join",
            Action::NetworkWifiLeave => "network.wifi_leave",
            Action::NetworkWifiScan => "network.wifi_scan",
            Action::NetworkWifiShare => "network.wifi_share",
            Action::NotificationsAddReminder => "notifications.add_reminder",
            Action::NotificationsCancelReminder => "notifications.cancel_reminder",
            Action::NotificationsClear => "notifications.clear",
            Action::NotificationsShowRecent => "notifications.show_recent",
            Action::NotificationsTest => "notifications.test",
            Action::OmafileSave => "omafile.save",
            Action::OmafileUse => "omafile.use",
            Action::PowerFirmware => "power.firmware",
            Action::PowerHibernate => "power.hibernate",
            Action::PowerLock => "power.lock",
            Action::PowerLogOut => "power.log_out",
            Action::PowerRemoveHibernation => "power.remove_hibernation",
            Action::PowerRestart => "power.restart",
            Action::PowerSetUpHibernation => "power.set_up_hibernation",
            Action::PowerShutDown => "power.shut_down",
            Action::PowerSuspend => "power.suspend",
            Action::ProfilesRemove => "profiles.remove",
            Action::ProfilesRestore => "profiles.restore",
            Action::ProfilesSave => "profiles.save",
            Action::ProfilesUpdate => "profiles.update",
            Action::ProfilesUse => "profiles.use",
            Action::SecurityAllowDocker => "security.allow_docker",
            Action::SecurityAllowPasswordlessStart => "security.allow_passwordless_start",
            Action::SecurityPasswordlessMinutes => "security.passwordless_minutes",
            Action::SecurityRemoveFingerprint => "security.remove_fingerprint",
            Action::SecurityRemoveKey => "security.remove_key",
            Action::SecurityRestrictDocker => "security.restrict_docker",
            Action::SecuritySetUpFingerprint => "security.set_up_fingerprint",
            Action::SecuritySetUpKey => "security.set_up_key",
            Action::SecuritySetUpSsh => "security.set_up_ssh",
            Action::SecurityStopPasswordlessStart => "security.stop_passwordless_start",
            Action::ServicesDisable => "services.disable",
            Action::ServicesEnable => "services.enable",
            Action::ServicesLog => "services.log",
            Action::ServicesRestart => "services.restart",
            Action::ServicesStart => "services.start",
            Action::ServicesStop => "services.stop",
            Action::SoftwareAdd => "software.add",
            Action::SoftwareCheckUpdates => "software.check_updates",
            Action::SoftwareRemove => "software.remove",
            Action::SystemBootColors => "system.boot_colors",
            Action::SystemEndProcess => "system.end_process",
            Action::SystemKillProcess => "system.kill_process",
            Action::SystemRestoreSnapshot => "system.restore_snapshot",
            Action::SystemSetChannel => "system.set_channel",
            Action::SystemSnapshot => "system.snapshot",
            Action::SystemSynchronizeClock => "system.synchronize_clock",
            Action::SystemUpdate => "system.update",
            Action::WorkspacesAssign => "workspaces.assign",
            Action::WorkspacesRelease => "workspaces.release",
            Action::WorkspacesSetLayout => "workspaces.set_layout",
        }
    }

    /// What it needs to know: each name, whether it is a "number", a "flag" or "text", and
    /// whether it must be given.
    pub fn takes(self) -> &'static [(&'static str, &'static str, bool)] {
        match self {
            Action::AccountsSetPicture => &[("file", "text", true)],
            Action::AgentsConnect => &[("id", "text", true), ("on", "flag", true)],
            Action::AppearanceAddIconSet => &[("address", "text", true)],
            Action::AppearanceAddTheme => &[("address", "text", true)],
            Action::AppearanceAddWallpaper => &[("file", "text", true)],
            Action::AppearanceRemoveIconSet => &[("name", "text", true)],
            Action::AppearanceRemoveTheme => &[("slug", "text", true)],
            Action::AppearanceRemoveWallpaper => &[("file", "text", true)],
            Action::AppsAddTerminal => &[("name", "text", true), ("command", "text", true)],
            Action::AppsAddWeb => &[("name", "text", true), ("address", "text", true)],
            Action::AppsOpen => &[("id", "text", true)],
            Action::AppsSetStartup => &[("id", "text", true), ("on", "flag", true)],
            Action::AppsUninstall => &[("id", "text", true)],
            Action::AudioMuteProgram => &[("program", "text", true), ("on", "flag", true)],
            Action::AudioSetProgramVolume => &[("program", "text", true), ("volume", "number", true)],
            Action::BarRemovePlugin => &[("id", "text", true)],
            Action::BarSetWidget => &[("id", "text", true), ("on", "flag", true)],
            Action::BluetoothConnect => &[("address", "text", true)],
            Action::BluetoothDisconnect => &[("address", "text", true)],
            Action::BluetoothForget => &[("address", "text", true)],
            Action::BluetoothPair => &[("address", "text", true)],
            Action::CaptureOpenFolder => &[("recordings", "flag", true)],
            Action::CaptureRecord => &[("fullscreen", "flag", true)],
            Action::CaptureScreenshot => &[("area", "text", true)],
            Action::DiagnosticsDiagnoseCrash => &[("name", "text", true)],
            Action::DiagnosticsEdit => &[("file", "text", true)],
            Action::DiagnosticsNotifyCrashes => &[("name", "text", true), ("on", "flag", true)],
            Action::DiagnosticsSave => &[("file", "text", true)],
            Action::DisksEject => &[("device", "text", true)],
            Action::DisksShowUsage => &[("path", "text", false)],
            Action::DisplaysArrange => &[("layout", "text", true)],
            Action::DisplaysSetBrightness => &[("display", "text", true), ("brightness", "number", true)],
            Action::DisplaysSetMode => &[("display", "text", true), ("mode", "text", true)],
            Action::DisplaysSetRotation => &[("display", "text", true), ("rotation", "text", true)],
            Action::DisplaysSetScale => &[("display", "text", true), ("scale", "text", true)],
            Action::DockMove => &[("id", "text", true), ("at", "number", true)],
            Action::DockPin => &[("id", "text", true), ("at", "number", false)],
            Action::DockUnpin => &[("id", "text", true)],
            Action::EnvironmentEdit => &[("name", "text", true)],
            Action::EnvironmentRemove => &[("name", "text", true)],
            Action::EnvironmentSet => &[("name", "text", true), ("value", "text", true)],
            Action::HooksAdd => &[("event", "text", true), ("file", "text", true)],
            Action::HooksEdit => &[("path", "text", true)],
            Action::HooksRemove => &[("path", "text", true)],
            Action::HooksSet => &[("path", "text", true), ("on", "flag", true)],
            Action::IdleDrawScreensaver => &[("file", "text", true)],
            Action::InputAddCompose => &[("keys", "text", true), ("text", "text", true), ("over", "flag", false)],
            Action::InputChangeCompose => &[("was", "text", true), ("keys", "text", true), ("text", "text", true), ("over", "flag", false)],
            Action::InputRemoveCompose => &[("keys", "text", true)],
            Action::KeysAddShortcut => &[("keys", "text", true), ("name", "text", true), ("command", "text", true)],
            Action::KeysChangeShortcut => &[("was", "text", true), ("keys", "text", true), ("name", "text", true), ("command", "text", true)],
            Action::KeysRemoveShortcut => &[("keys", "text", true)],
            Action::NetworkVpn => &[("id", "text", true), ("on", "flag", true)],
            Action::NetworkWifiForget => &[("name", "text", true)],
            Action::NetworkWifiJoin => &[("name", "text", true), ("password", "text", false)],
            Action::NotificationsAddReminder => &[("time", "text", true), ("message", "text", false)],
            Action::NotificationsCancelReminder => &[("unit", "text", true), ("message", "text", false), ("at", "number", false)],
            Action::OmafileSave => &[("file", "text", true)],
            Action::OmafileUse => &[("file", "text", true), ("check", "flag", true), ("as", "text", false)],
            Action::ProfilesRemove => &[("name", "text", true)],
            Action::ProfilesRestore => &[("as", "text", true)],
            Action::ProfilesSave => &[("name", "text", true)],
            Action::ProfilesUpdate => &[("name", "text", true)],
            Action::ProfilesUse => &[("name", "text", true), ("as", "text", false)],
            Action::ServicesDisable => &[("name", "text", true), ("user", "flag", true)],
            Action::ServicesEnable => &[("name", "text", true), ("user", "flag", true)],
            Action::ServicesLog => &[("name", "text", true), ("user", "flag", true)],
            Action::ServicesRestart => &[("name", "text", true), ("user", "flag", true)],
            Action::ServicesStart => &[("name", "text", true), ("user", "flag", true)],
            Action::ServicesStop => &[("name", "text", true), ("user", "flag", true)],
            Action::SoftwareRemove => &[("name", "text", true)],
            Action::SystemEndProcess => &[("pid", "text", true)],
            Action::SystemKillProcess => &[("pid", "text", true)],
            Action::SystemSetChannel => &[("channel", "text", true)],
            Action::WorkspacesAssign => &[("workspace", "text", true), ("display", "text", true), ("persistent", "flag", true)],
            Action::WorkspacesRelease => &[("workspace", "text", true)],
            Action::WorkspacesSetLayout => &[("workspace", "text", true), ("layout", "text", true)],
            _ => &[],
        }
    }
}

/// A row of `agents.installed`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AgentsInstalledRow {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub connected: bool,
    pub can_connect: bool,
}

impl Row for AgentsInstalledRow {
    const METRIC: Metric = Metric::AgentsInstalled;
}

/// A row of `appearance.colors`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppearanceColorsRow {
    pub name: String,
    pub value: String,
}

impl Row for AppearanceColorsRow {
    const METRIC: Metric = Metric::AppearanceColors;
}

/// A row of `appearance.icon_sets`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppearanceIconSetsRow {
    pub name: String,
    pub examples: String,
    pub own: bool,
}

impl Row for AppearanceIconSetsRow {
    const METRIC: Metric = Metric::AppearanceIconSets;
}

/// A row of `appearance.themes`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppearanceThemesRow {
    pub slug: String,
    pub name: String,
    pub dark: bool,
    pub own: bool,
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub accent: Option<String>,
}

impl Row for AppearanceThemesRow {
    const METRIC: Metric = Metric::AppearanceThemes;
}

/// A row of `appearance.wallpapers`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppearanceWallpapersRow {
    pub file: String,
    pub name: String,
    pub preview: String,
    pub own: bool,
}

impl Row for AppearanceWallpapersRow {
    const METRIC: Metric = Metric::AppearanceWallpapers;
}

/// A row of `apps.installed`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppsInstalledRow {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub source: String,
    pub icon: String,
    pub at_login: bool,
    pub uninstalls: Option<String>,
}

impl Row for AppsInstalledRow {
    const METRIC: Metric = Metric::AppsInstalled;
}

/// A row of `apps.startup`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AppsStartupRow {
    pub id: String,
    pub name: String,
    pub command: String,
    pub icon: String,
    pub on: bool,
    pub comment: Option<String>,
}

impl Row for AppsStartupRow {
    const METRIC: Metric = Metric::AppsStartup;
}

/// A row of `atmos.changes`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AtmosChangesRow {
    pub id: String,
    pub at: f64,
    pub when: Option<String>,
    pub name: String,
    pub was: Option<String>,
    pub now: String,
    pub was_called: Option<String>,
    pub now_called: Option<String>,
}

impl Row for AtmosChangesRow {
    const METRIC: Metric = Metric::AtmosChanges;
}

/// A row of `atmos.trials`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AtmosTrialsRow {
    pub name: String,
    pub until: f64,
    pub change: Option<String>,
}

impl Row for AtmosTrialsRow {
    const METRIC: Metric = Metric::AtmosTrials;
}

/// A row of `audio.programs`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct AudioProgramsRow {
    pub name: String,
    pub volume: f64,
    pub muted: bool,
    pub icon: String,
}

impl Row for AudioProgramsRow {
    const METRIC: Metric = Metric::AudioPrograms;
}

/// A row of `bar.widgets`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct BarWidgetsRow {
    pub id: String,
    pub name: String,
    pub about: String,
    pub replaces: String,
    pub on: bool,
    pub section: String,
    pub at: f64,
    pub own: bool,
}

impl Row for BarWidgetsRow {
    const METRIC: Metric = Metric::BarWidgets;
}

/// A row of `bluetooth.devices`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct BluetoothDevicesRow {
    pub address: String,
    pub name: String,
    pub kind: String,
    pub connected: bool,
    pub battery: Option<f64>,
}

impl Row for BluetoothDevicesRow {
    const METRIC: Metric = Metric::BluetoothDevices;
}

/// A row of `bluetooth.nearby`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct BluetoothNearbyRow {
    pub address: String,
    pub name: String,
    pub kind: String,
}

impl Row for BluetoothNearbyRow {
    const METRIC: Metric = Metric::BluetoothNearby;
}

/// A row of `diagnostics.crashes`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DiagnosticsCrashesRow {
    pub name: String,
    pub path: String,
    pub times: f64,
    pub notify: bool,
    pub last: Option<f64>,
}

impl Row for DiagnosticsCrashesRow {
    const METRIC: Metric = Metric::DiagnosticsCrashes;
}

/// A row of `diagnostics.hardware`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DiagnosticsHardwareRow {
    pub part: String,
    pub result: String,
    pub about: String,
}

impl Row for DiagnosticsHardwareRow {
    const METRIC: Metric = Metric::DiagnosticsHardware;
}

/// A row of `diagnostics.problems`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DiagnosticsProblemsRow {
    pub name: String,
    pub reason: String,
    pub file: Option<String>,
    pub holds: Option<String>,
    pub free: Option<f64>,
    pub explorable: Option<bool>,
}

impl Row for DiagnosticsProblemsRow {
    const METRIC: Metric = Metric::DiagnosticsProblems;
}

/// A row of `disks.drives`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DisksDrivesRow {
    pub device: String,
    pub model: String,
    pub size: f64,
    pub kind: String,
    pub health: String,
    pub ejects: Option<bool>,
    pub temperature: Option<f64>,
    pub worn: Option<f64>,
    pub hours: Option<f64>,
}

impl Row for DisksDrivesRow {
    const METRIC: Metric = Metric::DisksDrives;
}

/// A row of `disks.mounted`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DisksMountedRow {
    pub path: String,
    pub device: String,
    pub kind: String,
    pub size: f64,
    pub used: f64,
    pub free: f64,
    pub explorable: Option<bool>,
    pub encrypted: Option<bool>,
    pub drive: Option<String>,
}

impl Row for DisksMountedRow {
    const METRIC: Metric = Metric::DisksMounted;
}

/// A row of `displays.connected`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DisplaysConnectedRow {
    pub name: String,
    pub title: String,
    pub on: bool,
    pub mode: String,
    pub modes: String,
    pub scale: f64,
    pub scales: String,
    pub rotation: String,
    pub focused: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Row for DisplaysConnectedRow {
    const METRIC: Metric = Metric::DisplaysConnected;
}

/// A row of `displays.light`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DisplaysLightRow {
    pub name: String,
    pub brightness: f64,
}

impl Row for DisplaysLightRow {
    const METRIC: Metric = Metric::DisplaysLight;
}

/// A row of `dock.pinned`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DockPinnedRow {
    pub id: String,
}

impl Row for DockPinnedRow {
    const METRIC: Metric = Metric::DockPinned;
}

/// A row of `drivers.firmware`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct DriversFirmwareRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub available: String,
}

impl Row for DriversFirmwareRow {
    const METRIC: Metric = Metric::DriversFirmware;
}

/// A row of `environment.variables`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct EnvironmentVariablesRow {
    pub name: String,
    pub value: String,
    pub mine: bool,
    pub secret: bool,
    pub file: Option<String>,
}

impl Row for EnvironmentVariablesRow {
    const METRIC: Metric = Metric::EnvironmentVariables;
}

/// A row of `hardware.graphics`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct HardwareGraphicsRow {
    pub address: String,
    pub name: String,
    pub driver: String,
    pub memory: Option<f64>,
    pub version: Option<String>,
}

impl Row for HardwareGraphicsRow {
    const METRIC: Metric = Metric::HardwareGraphics;
}

/// A row of `hardware.memory`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct HardwareMemoryRow {
    pub slot: String,
    pub size: f64,
    pub kind: String,
    pub speed: String,
    pub maker: String,
}

impl Row for HardwareMemoryRow {
    const METRIC: Metric = Metric::HardwareMemory;
}

/// A row of `hooks.scripts`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct HooksScriptsRow {
    pub path: String,
    pub name: String,
    pub event: String,
    pub on: bool,
}

impl Row for HooksScriptsRow {
    const METRIC: Metric = Metric::HooksScripts;
}

/// A row of `input.compose`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct InputComposeRow {
    pub keys: String,
    pub text: String,
    pub own: bool,
}

impl Row for InputComposeRow {
    const METRIC: Metric = Metric::InputCompose;
}

/// A row of `input.devices`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct InputDevicesRow {
    pub id: String,
    pub name: String,
    pub kind: String,
}

impl Row for InputDevicesRow {
    const METRIC: Metric = Metric::InputDevices;
}

/// A row of `keys.shortcuts`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct KeysShortcutsRow {
    pub id: String,
    pub keys: String,
    pub does: String,
    pub also: String,
    pub command: Option<String>,
    pub group: Option<String>,
}

impl Row for KeysShortcutsRow {
    const METRIC: Metric = Metric::KeysShortcuts;
}

/// A row of `network.interfaces`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct NetworkInterfacesRow {
    pub name: String,
    pub kind: String,
    pub state: String,
    pub connection: String,
    pub address: String,
    pub hardware: String,
    pub network: Option<String>,
}

impl Row for NetworkInterfacesRow {
    const METRIC: Metric = Metric::NetworkInterfaces;
}

/// A row of `network.listening`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct NetworkListeningRow {
    pub id: String,
    pub protocol: String,
    pub port: f64,
    pub address: String,
    pub program: String,
    pub app: String,
    pub service: String,
    pub open: bool,
}

impl Row for NetworkListeningRow {
    const METRIC: Metric = Metric::NetworkListening;
}

/// A row of `network.vpns`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct NetworkVpnsRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub on: bool,
    pub needs: Option<String>,
}

impl Row for NetworkVpnsRow {
    const METRIC: Metric = Metric::NetworkVpns;
}

/// A row of `network.wifi_networks`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct NetworkWifiNetworksRow {
    pub name: String,
    pub signal: f64,
    pub secure: bool,
    pub connected: bool,
    pub saved: bool,
}

impl Row for NetworkWifiNetworksRow {
    const METRIC: Metric = Metric::NetworkWifiNetworks;
}

/// A row of `notifications.reminders`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct NotificationsRemindersRow {
    pub unit: String,
    pub message: String,
    pub left: f64,
    pub at: f64,
    pub clock: String,
}

impl Row for NotificationsRemindersRow {
    const METRIC: Metric = Metric::NotificationsReminders;
}

/// A row of `profiles.saved`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct ProfilesSavedRow {
    pub name: String,
    pub settings: f64,
    pub active: bool,
    pub differs: String,
}

impl Row for ProfilesSavedRow {
    const METRIC: Metric = Metric::ProfilesSaved;
}

/// A row of `services.system`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct ServicesSystemRow {
    pub name: String,
    pub about: String,
    pub state: String,
    pub running: bool,
    pub failed: bool,
    pub at_start: bool,
    pub can_enable: bool,
}

impl Row for ServicesSystemRow {
    const METRIC: Metric = Metric::ServicesSystem;
}

/// A row of `services.user`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct ServicesUserRow {
    pub name: String,
    pub about: String,
    pub state: String,
    pub running: bool,
    pub failed: bool,
    pub at_start: bool,
    pub can_enable: bool,
}

impl Row for ServicesUserRow {
    const METRIC: Metric = Metric::ServicesUser;
}

/// A row of `software.packages`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct SoftwarePackagesRow {
    pub name: String,
    pub version: String,
    pub about: String,
    pub size: f64,
    pub source: String,
}

impl Row for SoftwarePackagesRow {
    const METRIC: Metric = Metric::SoftwarePackages;
}

/// A row of `software.updates`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct SoftwareUpdatesRow {
    pub name: String,
    pub version: String,
    pub available: String,
    pub restart: Option<bool>,
    pub about: Option<String>,
}

impl Row for SoftwareUpdatesRow {
    const METRIC: Metric = Metric::SoftwareUpdates;
}

/// A row of `system.channels`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct SystemChannelsRow {
    pub id: String,
    pub on: bool,
}

impl Row for SystemChannelsRow {
    const METRIC: Metric = Metric::SystemChannels;
}

/// A row of `system.processes`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct SystemProcessesRow {
    pub pid: String,
    pub name: String,
    pub user: String,
    pub cpu: f64,
    pub memory: f64,
    pub own: bool,
    pub parts: f64,
    pub app: String,
    pub icon: String,
    pub folder: Option<String>,
    pub about: Option<String>,
}

impl Row for SystemProcessesRow {
    const METRIC: Metric = Metric::SystemProcesses;
}

/// A row of `workspaces.layouts`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct WorkspacesLayoutsRow {
    pub workspace: String,
    pub layout: String,
}

impl Row for WorkspacesLayoutsRow {
    const METRIC: Metric = Metric::WorkspacesLayouts;
}

/// A row of `workspaces.open`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct WorkspacesOpenRow {
    pub name: String,
    pub display: String,
    pub windows: f64,
    pub apps: String,
}

impl Row for WorkspacesOpenRow {
    const METRIC: Metric = Metric::WorkspacesOpen;
}

/// A row of `workspaces.rules`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct WorkspacesRulesRow {
    pub workspace: String,
    pub display: String,
    pub persistent: bool,
    pub removable: bool,
}

impl Row for WorkspacesRulesRow {
    const METRIC: Metric = Metric::WorkspacesRules;
}
