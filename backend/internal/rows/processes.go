package rows

import (
	"fmt"
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Processes are the programs that run, and what they are. A browser is one program and dozens of processes.
func Processes(m machine.Machine) []view.Entry {
	all := m.Rows("system.processes")
	var out []view.Entry
	for _, r := range all {
		out = append(out, process(all, r))
	}
	return out
}

func process(all []metric.Row, r metric.Row) view.Entry {
	pid, name := r.Text("pid"), r.Text("name")
	parts := int(r.Number("parts"))
	many := parts > 1
	twin := many && twice(all, r)
	one := "process " + pid
	which := one
	switch {
	case twin:
		which = fmt.Sprintf("%s and %s", one, others(parts))
	case many:
		which = fmt.Sprintf("%d processes", parts)
	}
	title, also := knownAs(r.Text("app"), name)
	user := r.Text("user")
	if r.Flag("own") {
		user = ""
	}
	folder, place := folderOf(r)
	about := processAbout(r)
	first, then := about, view.Details(which)
	// What tells one from another of its name comes first, as the end is cut off where there is little room.
	if oneOfMany(all, r) {
		first, then = then, about
	}
	detail := slices.Concat(view.Details(folder), first, then, view.Details(also), view.Details(user))
	if len(detail) > 0 {
		detail[0] = words.Capital(detail[0])
	}
	memory := r.Number("memory")
	amount := ""
	if memory > 0 {
		amount = words.InMemory(memory)
	}
	e := view.Entry{
		Key: pid, Title: title, Detail: detail, Weight: memory, Placed: folder != "",
		Value: busy(r.Number("cpu")), Amount: &amount, Mark: view.App(r.Text("icon")),
	}
	// Atmos itself needs its service.
	if !r.Flag("own") || name == "atmosd" {
		return e
	}
	asked, stopped := closing(r, twin, parts, place)
	end := view.Run("system.end_process", view.Args{"pid": pid}, pid)
	kill := view.Run("system.kill_process", view.Args{"pid": pid}, pid)
	e.Buttons = []view.Button{confirmed("End", asked, end), confirmed("Force quit", stopped, kill)}
	return e
}

// twice is whether a program was started more than once, each with processes of its own.
func twice(all []metric.Row, r metric.Row) bool {
	name, _ := knownAs(r.Text("app"), r.Text("name"))
	for _, other := range all {
		if other.Text("pid") == r.Text("pid") || other.Number("parts") <= 1 {
			continue
		}
		if same, _ := knownAs(other.Text("app"), other.Text("name")); same == name {
			return true
		}
	}
	return false
}

// oneOfMany is whether another process has the same name, about and owner, so that it has to be told apart.
func oneOfMany(all []metric.Row, r metric.Row) bool {
	return slices.ContainsFunc(all, func(other metric.Row) bool {
		return other.Text("pid") != r.Text("pid") && other.Text("name") == r.Text("name") &&
			other.Text("about") == r.Text("about") && other.Flag("own") == r.Flag("own")
	})
}

// others is how many other processes there are beside one.
func others(parts int) string {
	if parts-1 == 1 {
		return "1 other"
	}
	return fmt.Sprintf("%d others", parts-1)
}

// folderOf is where a process runs, if atmosd knows: the folder, and how that reads in a sentence.
func folderOf(r metric.Row) (string, string) {
	folder, ok := r["folder"].(string)
	switch {
	case !ok:
		return "", ""
	case folder == "~":
		return "Home folder", " in your home folder"
	}
	return folder, " in " + folder
}

// processAbout is the role of a system program, or else what it says it is.
func processAbout(r metric.Row) view.Detail {
	if role, ok := r["role"].(string); ok {
		return view.Details(role)
	}
	return tellingFirst(described(r.Text("name"), r.Text("about")))
}

// closing is what ending a process asks first, and what it does, as the process is one of several or is alone.
func closing(r metric.Row, twin bool, parts int, place string) (string, string) {
	pid := r.Text("pid")
	var asked, stopped string
	switch {
	case twin:
		asked = fmt.Sprintf("Process %s%s and %s are asked to close", pid, place, others(parts))
		stopped = fmt.Sprintf("Process %s%s and %s are stopped at once", pid, place, others(parts))
	case parts > 1:
		asked = "The program is asked to close"
		stopped = fmt.Sprintf("All %d of its processes are stopped at once", parts)
	default:
		asked = fmt.Sprintf("Process %s%s is asked to close", pid, place)
		stopped = fmt.Sprintf("Process %s%s is stopped at once", pid, place)
	}
	if ending, ok := r["ending"].(string); ok {
		return ending, ending
	}
	return asked + ". Unsaved work may be lost.", stopped + ". Unsaved work is lost."
}

// busy is the load of a program. One that keeps many threads busy has thousands, and there is room for five characters.
func busy(cpu float64) string {
	if cpu < 99.95 {
		return fmt.Sprintf("%.1f%%", cpu)
	}
	return fmt.Sprintf("%.0f%%", cpu)
}
