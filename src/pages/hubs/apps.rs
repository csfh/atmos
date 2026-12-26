//! The pages in the group Apps of the sidebar.

use crate::hub::Hub;
use crate::metrics::{Action, Metric as M};
use crate::pages::Columns::{Amounts, Switches, Value};
use crate::pages::buttons::run;
use crate::pages::section::set;
use crate::pages::tables::list;
use crate::pages::{Item, lists};
use crate::state::{Asks, Field};

page! { DEFAULTS
    "Default apps" [
        set(M::DefaultsBrowser, "Browser", ""),
        set(M::DefaultsTerminal, "Terminal", ""),
        set(M::DefaultsEditor, "Editor", ""),
        set(M::DefaultsAgent, "Coding agent", ""),
        Item::Note("Only installed apps are listed."),
    ]
    "Related" [Item::Link(Hub::Agentic), Item::Link(Hub::Applications)]
}

page! { AGENTIC
    "Coding agents" [
        Item::Note("Connected agents can read these pages, change settings and devices, and undo changes. They can't see environment variables, reminders, or Compose sequences, or change accounts, security, or system settings such as the hostname. What needs your password still asks you. They connect through an MCP server, which `atmos mcp` starts."),
        list(&[M::AgentsInstalled], lists::agents, "No coding agents are installed").heads("Coding agent", Switches("Connected")).item(),
    ]
    "Related" [Item::Link(Hub::Defaults), Item::Link(Hub::Changes)]
}

page! { APPLICATIONS
    "Startup apps" [list(&[M::AppsStartup], lists::startup, "No apps start at login").heads("App", Switches("Starts at login")).item()]
    "Installed apps" [
        run(Action::AppsAddWeb, "Add a web app", "Opens a website in its own window, with the website's icon.", "Add")
            .fields(&[Field::new("name", "Name").example("Wikipedia"), Field::new("address", "Website address").example("wikipedia.org")]).item(),
        run(Action::AppsAddTerminal, "Add a terminal app", "Runs a command in a terminal window when you open it.", "Add")
            .fields(&[Field::new("name", "Name").example("System monitor"), Field::new("command", "Command").long().example("btop")]).item(),
        list(&[M::AppsInstalled], lists::apps, "No apps").find("Search apps").orders(&["App", "Starts at login"]).heads("App", Switches("Starts at login")).kept().item(),
    ]
}

page! { SOFTWARE
    "Updates" [
        run(Action::SoftwareCheckUpdates, "Check for updates", "The list is also refreshed every hour.", "Check").item(),
        run(Action::SystemUpdate, "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update").item(),
        list(&[M::SoftwareUpdates], lists::updates, "Everything is up to date").well().find("Search updates").heads("Package", Value("Version")).kept().item(),
    ]
    "Installed packages" [
        run(Action::SoftwareAdd, "Install a package", "Choose one in Omarchy's package search. Opens in a terminal window.", "Browse").item(),
        list(&[M::SoftwarePackages], lists::packages, "No packages").find("Search packages").orders(&["Package", "Size"]).long()
            .heads("Package", Amounts(["Version", "Size"])).item(),
    ]
}

page! { HOOKS
    "Hook scripts" [
        run(Action::HooksAdd, "Add a script", "Runs a Bash script when something happens.", "Choose an event")
            .each(("event", &["theme-set", "font-set", "post-boot", "post-update", "battery-low", "pre-refresh-pacman"], lists::happens))
            .file(Asks::Open(&[])).item(),
        run(Action::HooksOpenFolder, "Scripts folder", "Each event has a folder in `~/.config/omarchy/hooks`.", "Open").item(),
        list(&[M::HooksScripts], lists::hooks, "No scripts").find("Search scripts").heads("Script", Switches("Runs")).item(),
    ]
}

page! { ENVIRONMENT
    "Environment variables" [
        run(Action::EnvironmentSet, "Add a variable", "Applies to programs you open from now on. Variables you set are listed first.", "Add")
            .fields(&[Field::new("name", "Name").example("EDITOR"), Field::new("value", "Value").long().named().example("nvim")]).item(),
        list(&[M::EnvironmentVariables], lists::variables, "No variables").find("Search variables").kept().item(),
    ]
}
