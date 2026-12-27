//! The pages in the group Admin of the sidebar.

use super::CLOSES;
use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::pages::Columns::{Both, Value};
use crate::pages::attention::NO_RESTART;
use crate::pages::buttons::run;
use crate::pages::section::{set, with};
use crate::pages::tables::list;
use crate::pages::{Item, While, lists};
use crate::state::Asks;

page! { SYSTEM
    "About this machine" [
        set(M::SystemHostname, "Hostname", "The name of this machine on the network. Asks for your password."),
        set(M::SystemOmarchy, "Omarchy version", ""),
        set(M::SystemKernel, "Kernel version", ""),
        set(M::SystemUptime, "Uptime", ""),
    ]
    "Time and region" [
        set(M::SystemTimezone, "Time zone", "Asks for your password."),
        set(M::SystemNetworkTime, "Set the time automatically", "Asks for your password."),
        with(M::SystemClock, "Clock", "Compared with internet time.", &[
            (While::Says("Not synchronized"), run(Action::SystemSynchronizeClock, "Synchronize the clock", "", "Synchronize")),
        ]),
        set(M::SystemLanguage, "Language", "Used by newly opened apps, but not by Atmos."),
        set(
            M::SystemFormats,
            "Date and number format",
            "Also sets currency, units, and paper size for newly opened apps.",
        ),
    ]
    "Updates" [
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update")
            .count(M::SoftwareUpdates, lists::waiting).item(),
        set(M::SystemAutomaticUpdates, "Update automatically", "Updates at night, or later if the machine was off, and creates a snapshot first. Asks for your password only once."),
        set(M::SystemUpdateReminder, "Notify me about updates", "Checks for updates once a day."),
        with(M::SystemRestartNeeded, "Restart needed", "", &[
            (While::Not(NO_RESTART), run(Action::PowerRestart, "Restart now", "", "Restart")
                .confirm(CLOSES)),
        ]),
    ]
    "Update channel" [
        Item::Note("Which releases of Omarchy this machine gets."),
        list(&[M::SystemChannels], lists::channels, "No update channels").item(),
    ]
    "Snapshots" [
        run(Action::SystemSnapshot, "Create a snapshot", "Saves the system as it is now, in case an update goes wrong. Opens in a terminal window.", "Create").item(),
        run(Action::SystemRestoreSnapshot, "Restore a snapshot", "Returns the system to a snapshot that you choose. Opens in a terminal window.", "Restore").item(),
        set(M::StartupSnapshots, "Keep this many snapshots", "The oldest are deleted when there are more. Asks for your password."),
    ]
    "Startup" [
        set(M::StartupKernel, "Kernel to start", "Asks for your password. Changes apply after a restart."),
        set(M::StartupMenuTime, "Show the boot menu for", "To choose a kernel or a snapshot. Asks for your password."),
    ]
    "Related" [Item::Link(Hub::Hardware), Item::Link(Hub::Software), Item::Link(Hub::Diagnostics)]
}

page! { TWEAKS
    "Memory and disk writes" [
        Item::Note("Every setting on this page asks for your password, except crash notifications."),
        set(M::TweaksSwappiness, "Swappiness", "Lower values keep programs in memory instead of swap. Linux\u{a0}default:\u{a0}60."),
        set(M::MemorySwapCompression, "Swap compression", "Of the swap in memory. Changes apply after a restart."),
        set(M::TweaksCachePressure, "Cache pressure", "How readily the kernel clears cached file names. Linux\u{a0}default:\u{a0}100."),
        set(M::TweaksDirtyBackground, "Background write threshold", "Memory that unwritten data can fill before writing starts. Linux\u{a0}default:\u{a0}10%."),
        set(M::TweaksDirtyRatio, "Unwritten data limit", "Beyond this, programs wait until unwritten data is on the disk. Linux\u{a0}default:\u{a0}20%."),
    ]
    "Files and crash reports" [
        set(M::TweaksFileWatches, "File watch limit", "How many files programs such as editors can watch. Arch\u{a0}Linux default:\u{a0}524,288."),
        set(M::TweaksTrim, "Weekly TRIM", "Tells SSDs which space is free once a week, which keeps them fast."),
        set(M::TweaksCrashReports, "Notify me about crashes", ""),
    ]
    "Related" [Item::Link(Hub::Diagnostics)]
}

page! { OMAFILE
    "Settings file" [
        run(Action::OmafileSave, "Save settings to a file", "Writes your settings as Markdown, which you can read, keep, and share.", "Save as")
            .file(Asks::Save("omafile.md")).item(),
        run(Action::OmafileUse, "Load settings from a file", "Shows what would change before replacing your settings.", "Choose")
            .file(Asks::Open(&["md"])).item(),
        Item::Note("The file contains no passwords, and can't change settings that need one."),
    ]
    "Related" [Item::Link(Hub::Profiles), Item::Link(Hub::Changes)]
}

page! { ACCOUNTS
    "Your account" [
        set(M::AccountsFullName, "Full name", "Asks for your password."),
        set(M::AccountsUser, "Username", ""),
        with(M::AccountsPicture, "Picture", "Shown on the login screen.", &[
            (While::Always, run(Action::AccountsSetPicture, "Change the picture", "", "Choose")
                .file(Asks::Open(&["png", "jpg", "jpeg", "webp"]))),
        ]),
        run(Action::AccountsPassword, "Password", "An encrypted system drive gets the same password. Opens in a terminal window, so Atmos never sees it.", "Change").item(),
    ]
    "Git" [
        set(M::AccountsGitName, "Git name", "Shown on your commits."),
        set(M::AccountsGitEmail, "Git email", "Shown on your commits."),
        Item::Note("The Compose sequences Space n and Space e type what you set here."),
    ]
    "Your groups" [list(&[M::AccountsGroups, M::AccountsUser], lists::groups, "No groups").item()]
    "Related" [Item::Link(Hub::Security)]
}

page! { SECURITY
    "Network access" [
        set(M::SecurityFirewall, "Firewall", "Blocks incoming connections you haven't allowed. Asks for your password."),
        run(Action::SecuritySetUpSsh, "Set up SSH", "Adds a key for signing in, turns off passwords for SSH, and opens the firewall. Opens in a terminal window.", "Set up").item(),
        set(M::SecuritySshServer, "SSH server", "Lets other machines sign in to this one. Asks for your password."),
        set(M::SecuritySshSignIn, "SSH sign-in method", "Keys are safer than a password. Set up SSH allows only keys."),
        set(M::SecuritySshCommand, "SSH sign-in command", ""),
    ]
    "Sign-in methods" [
        with(M::SecurityFingerprint, "Fingerprint", "Approves system changes and unlocks the screen instead of your password.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpFingerprint, "Set up a fingerprint", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveFingerprint, "Remove the fingerprint", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
        with(M::SecurityKey, "Security key", "Approves system changes instead of your password, but doesn't unlock the screen.", &[
            (While::Says("Not set up"), run(Action::SecuritySetUpKey, "Set up a security key", "", "Set up")),
            (While::Says("Set up"), run(Action::SecurityRemoveKey, "Remove the security key", "", "Remove")
                .confirm("You will need your password again.")),
        ]),
    ]
    "SSH keys" [set(M::SecuritySshAgent, "SSH agent", "Can remember the passphrases of your keys. Works everywhere after you log in again.")]
    "Administrator access" [
        with(M::SecurityPasswordlessSudo, "Skip password prompts", "Lets every program you run make system changes for 15 minutes.", &[
            (While::Is(false), run(Action::SecurityPasswordlessMinutes, "Allow skipping passwords for 15 minutes", "", "Allow")
                .confirm("Meanwhile, any program you run can change the whole system without asking.")),
        ]),
        with(M::SecurityPasswordlessDocker, "Docker without a password", "Lets every program you run control the whole machine. Changes apply after a restart.", &[
            (While::Is(false), run(Action::SecurityAllowDocker, "Allow Docker without a password", "", "Allow")
                .confirm("Through Docker, any program you run can change the whole system without asking.")),
            (While::Is(true), run(Action::SecurityRestrictDocker, "Ask for a password to use Docker", "", "Turn off")),
        ]),
    ]
    "Startup and encryption" [
        set(M::SecuritySecureBoot, "Secure Boot", "Lets only signed systems start. You change it in the machine's firmware."),
        set(M::SecurityFirmwareLevel, "Firmware protection", "How well the firmware protects this machine, as fwupd rates it."),
        set(M::SecurityDriveEncryption, "System drive encryption", "Protects your files if the drive is stolen."),
        with(M::SecurityPasswordlessStart, "Start without a password", "Unlocks the system drive by itself. The screen isn't locked after sleep either.", &[
            (While::Says("Off"), run(Action::SecurityAllowPasswordlessStart, "Allow starting without a password", "", "Allow")
                .confirm("Anyone who has this machine can then start it and read your files. You choose for how long in a terminal window.")),
            (While::Not("Off"), run(Action::SecurityStopPasswordlessStart, "Ask for a password at startup", "", "Turn off")),
        ]),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::Network), Item::Link(Hub::Accounts)]
}

page! { SERVICES
    "Your services" [
        // Most have none, and nothing else would say why.
        Item::Note("Most services without a switch start when something needs them."),
        list(&[M::ServicesUser], lists::user_services, "No services").find("your services").holds("services").orders(&["Status", "Service", "Starts at login"])
            .heads("Service", Both("Status", "Starts at login")).kept().item(),
    ]
    "System services" [
        Item::Note("Changes ask for your password. Most services without a switch start when something needs them."),
        list(&[M::ServicesSystem], lists::system_services, "No services").find("system services").orders(&["Status", "Service", "Starts at boot"])
            .heads("Service", Both("Status", "Starts at boot")).kept().item(),
    ]
}

page! { DIAGNOSTICS
    "Problems" [list(&[M::DiagnosticsProblems], lists::problems, "Nothing is wrong").well().item()]
    "Hardware check" [
        Item::Note("Checks whether the parts of this machine have working drivers. Parts that it doesn't have are left out."),
        list(&[M::DiagnosticsHardware], lists::checked, "Nothing to check").heads("Part", Value("Result")).item(),
    ]
    "Diagnostic report" [
        run(Action::DiagnosticsCopy, "Copy a report", "Lists your hardware and any problems, without your name or addresses.", "Copy").item(),
        run(Action::DiagnosticsSave, "Save a report", "Saves the same report as a file.", "Save as")
            .file(Asks::Save("atmos-report.md")).item(),
    ]
    "Crashed programs" [
        Item::Note("Crashes in the last 30 days. Diagnose asks your coding agent for the cause. The switch is for crash notifications."),
        list(&[M::DiagnosticsCrashes, M::TweaksCrashReports], lists::crashed, "No programs crashed").find("programs").orders(&["Crashes", "Program", "Notify"])
            .heads("Program", Both("Crashes", "Notify")).item(),
    ]
    "Related" [Item::Link(Hub::Sentinel), Item::Link(Hub::System), Item::Link(Hub::Tweaks)]
}

page! { CHANGES
    "Recent changes" [
        list(&[M::AtmosChanges, M::AppsInstalled], lists::changes, "No changes yet").find("changes").filled("Settings you change appear here.").kept().item(),
    ]
    "Reset" [
        run(Action::AtmosReset, "Undo all changes", "Does everything in this list. Your files are copied first.", "Undo all")
            .confirm("Every setting goes back to what it was before Atmos changed it, and saved profiles are removed. History stays.").item(),
        list(&[M::AtmosResetPlan], lists::reset_plan, "Nothing to undo").find("what is undone").holds("changes").item(),
    ]
}
