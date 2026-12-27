package pages

var tweaksPage = Page{
	Slug: "tweaks", Group: Admin, Label: "Tweaks",
	About: "Kernel and memory settings.",
	Sections: []Section{
		{"Memory and disk writes", []Item{
			note("Every setting on this page asks for your password, except crash notifications."),
			set("tweaks.swappiness", "Swappiness", "Lower values keep programs in memory instead of swap. Linux\u00a0default:\u00a060."),
			set("memory.swap_compression", "Swap compression", "Of the swap in memory. Changes apply after a restart."),
			set("tweaks.cache_pressure", "Cache pressure", "How readily the kernel clears cached file names. Linux\u00a0default:\u00a0100."),
			set("tweaks.dirty_background", "Background write threshold", "Memory that unwritten data can fill before writing starts. Linux\u00a0default:\u00a010%."),
			set("tweaks.dirty_ratio", "Unwritten data limit", "Beyond this, programs wait until unwritten data is on the disk. Linux\u00a0default:\u00a020%."),
		}},
		{"Files and crash reports", []Item{
			set("tweaks.file_watches", "File watch limit", "How many files programs such as editors can watch. Arch\u00a0Linux default:\u00a0524,288."),
			set("tweaks.trim", "Weekly TRIM", "Tells SSDs which space is free once a week, which keeps them fast."),
			set("tweaks.crash_reports", "Notify me about crashes", ""),
		}},
		{"Related", []Item{
			link("diagnostics"),
		}},
	},
}
