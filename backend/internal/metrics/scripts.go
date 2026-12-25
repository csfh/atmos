package metrics

import (
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// runsScripts are the programs that are known by what they run.
var runsScripts = regexp.MustCompile(`^(python|node|bun|deno|ruby|perl|php|lua|java|sh|bash|zsh|fish)[0-9.]*$`)

// The options of each after which code comes, or nothing as it reads that from elsewhere, and those that have a
// value of their own.
var (
	codeAfter = map[string]string{
		"python": "c", "node": "ep", "bun": "ep", "ruby": "e", "perl": "eE", "php": "rBRE", "lua": "e",
		"sh": "cs", "bash": "cs", "zsh": "cs", "fish": "cC",
	}
	valueAfter = map[string][]string{
		"python": {"-W", "-X"}, "node": {"-r", "--require", "--import", "--loader", "-C", "--conditions", "--env-file"},
		"bun": {"-r", "--preload", "--cwd"}, "deno": {"-c", "--config"}, "ruby": {"-I", "-r", "-C"}, "perl": {"-I"},
		"php": {"-c", "-d"}, "lua": {"-l"}, "java": {"-cp", "-classpath", "--class-path", "-p", "--module-path"},
		"sh": {"-o"}, "bash": {"-o", "-O", "--rcfile", "--init-file"}, "zsh": {"-o"},
	}
)

// scriptOf is the name of the script that a program like Python was given, or "". What else it was told may be
// secret, so that nothing is said where it isn't clear.
func scriptOf(h *Host, pid, name string) string {
	found := runsScripts.FindStringSubmatch(name)
	if found == nil {
		return ""
	}
	name = found[1]
	line, err := h.File("/proc/" + pid + "/cmdline")
	if err != nil {
		return "" // It has ended.
	}
	args := strings.Split(strings.TrimRight(string(line), "\x00"), "\x00")
	for i := 1; i < len(args); i++ {
		arg := args[i]
		option, long := strings.HasPrefix(arg, "-"), strings.HasPrefix(arg, "--")
		switch {
		case slices.Contains(valueAfter[name], arg):
			i++
		case arg == "-" || arg == "--eval" || arg == "--print":
			return ""
		case option && !long && strings.ContainsAny(arg, codeAfter[name]):
			return ""
		case option:
		case arg == "run" && (name == "bun" || name == "deno"):
		default:
			return scriptName(arg)
		}
	}
	return ""
}

// scriptName is what a script is called, with its folder where many have the same name.
func scriptName(path string) string {
	const longest = 60
	if strings.Contains(path, "://") {
		return "" // An address can have a password in it.
	}
	folder, name := "", path
	if at := strings.LastIndex(path, "/"); at >= 0 {
		folder, name = path[:at], path[at+1:]
	}
	stem, _, _ := strings.Cut(name, ".")
	common := []string{"index", "main", "__main__", "server", "app", "cli", "run", "start"}
	if folder = folder[strings.LastIndex(folder, "/")+1:]; folder != "" && slices.Contains(common, stem) {
		name = folder + "/" + name
	}
	if len(name) > longest || strings.ContainsFunc(name, func(r rune) bool { return r < ' ' }) {
		return ""
	}
	return name
}
