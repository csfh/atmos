package metric

// Launch starts a program that outlives atmosd, such as a terminal.
func (h *Host) Launch(name string, args ...string) error {
	return h.LaunchWith(nil, name, args...)
}

// LaunchWith is Launch with NAME=value variables that only the program sees.
func (h *Host) LaunchWith(variables []string, name string, args ...string) error {
	// Without the property all that the program leaves behind is ended with it: the app that gtk-launch opens, or
	// what holds the clipboard.
	run := []string{"--user", "--quiet", "--collect", "--property=ExitType=cgroup"}
	for _, v := range variables {
		run = append(run, "--setenv="+v)
	}
	return h.Run("systemd-run", append(append(run, "--", name), args...)...)
}
