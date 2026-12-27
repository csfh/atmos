package pages

var securityPage = Page{
	Slug: "security", Group: Admin, Label: "Security",
	About: "Firewall, remote access, and sign-in methods.",
	Sections: []Section{
		{"Network access", []Item{
			set("security.firewall", "Firewall", "Blocks incoming connections you haven't allowed. Asks for your password."),
			run("security.set_up_ssh", "Set up SSH", "Adds a key for signing in, turns off passwords for SSH, and opens the firewall. Opens in a terminal window.", "Set up"),
			set("security.ssh_server", "SSH server", "Lets other machines sign in to this one. Asks for your password."),
			set("security.ssh_sign_in", "SSH sign-in method", "Keys are safer than a password. Set up SSH allows only keys."),
			set("security.ssh_command", "SSH sign-in command", ""),
		}},
		{"Sign-in methods", []Item{
			with("security.fingerprint", "Fingerprint", "Approves system changes and unlocks the screen instead of your password.",
				whileNone(run("security.set_up_fingerprint", "Set up a fingerprint", "", "Set up")),
				whileSome(run("security.remove_fingerprint", "Remove the fingerprint", "", "Remove").confirm("You will need your password again."))),
			with("security.key", "Security key", "Approves system changes instead of your password, but doesn't unlock the screen.",
				whileNone(run("security.set_up_key", "Set up a security key", "", "Set up")),
				whileSome(run("security.remove_key", "Remove the security key", "", "Remove").confirm("You will need your password again."))),
		}},
		{"SSH keys", []Item{
			set("security.ssh_agent", "SSH agent", "Can remember the passphrases of your keys. Works everywhere after you log in again."),
		}},
		{"Administrator access", []Item{
			with("security.passwordless_sudo", "Skip password prompts", "Lets every program you run make system changes for 15 minutes.",
				whileOff(run("security.passwordless_minutes", "Allow skipping passwords for 15 minutes", "", "Allow").confirm("Meanwhile, any program you run can change the whole system without asking."))),
			with("security.passwordless_docker", "Docker without a password", "Lets every program you run control the whole machine. Changes apply after a restart.",
				whileOff(run("security.allow_docker", "Allow Docker without a password", "", "Allow").confirm("Through Docker, any program you run can change the whole system without asking.")),
				whileOn(run("security.restrict_docker", "Ask for a password to use Docker", "", "Turn off"))),
		}},
		{"Startup and encryption", []Item{
			set("security.secure_boot", "Secure Boot", "Lets only signed systems start. You change it in the machine's firmware."),
			set("security.firmware_level", "Firmware protection", "How well the firmware protects this machine, as fwupd rates it."),
			set("security.drive_encryption", "System drive encryption", "Protects your files if the drive is stolen."),
			with("security.passwordless_start", "Start without a password", "Unlocks the system drive by itself. The screen isn't locked after sleep either.",
				whileNone(run("security.allow_passwordless_start", "Allow starting without a password", "", "Allow").confirm("Anyone who has this machine can then start it and read your files. You choose for how long in a terminal window.")),
				whileSome(run("security.stop_passwordless_start", "Ask for a password at startup", "", "Turn off"))),
		}},
		{"Related", []Item{
			link("sentinel"),
			link("network"),
			link("accounts"),
		}},
	},
}
