package mcp

const instructions = `Reads and changes the settings of this Omarchy desktop, as the Atmos window does.
Call list with what it is about to see the names, then read or set. What there can be several of, such as displays, webcams and USB devices, is in a table: read that, then use run with an action.
Everything that is changed is in changes. undo takes the last change back, and redo makes it again.
Some readings are private, such as environment variables, which may hold passwords: read them only if the task needs it. Ask the user before an action that isn't remembered, as nothing can undo it, and before any change to security, accounts or other agents.`

const onTrial = "A change that could leave the screen, the keyboard or the mouse unusable is on trial: its change has until, and it is undone at that time unless it is kept."

// tool is one that an agent can call.
type tool struct {
	name, about string
	// reads is that it changes nothing, and destroys that it may do what can't be undone.
	reads, destroys bool
	needs           []string
	takes           map[string]any
	call            func(given, Ask) (any, error)
}

var tools = []tool{
	{
		name: "list", reads: true, call: list,
		about: "List all settings and readings with their kind, limits and options, what the window calls them, and whether set can change them, and all actions with what they take. Choices without options here have them in what read answers. An action that is remembered is in changes, and one with a table is for the rows of that.",
		takes: map[string]any{"about": about("string", "Only what has a name that begins so, such as windows., or what a search finds for these words, such as night light.")},
	},
	{
		name: "read", reads: true, call: asks("metrics.get", map[string]string{"names": "names"}),
		about: "Read settings, readings and tables by name. One that is unavailable has the reason, and in mend the action that would help, if there is one.",
		needs: []string{"names"}, takes: map[string]any{"names": map[string]any{"type": "array", "items": word}},
	},
	{
		name: "pages", reads: true, call: asks("pages.list", nil),
		about: "List the pages of the window, with what each is about.",
	},
	{
		name: "page", reads: true, call: asks("pages.get", map[string]string{"key": "page"}),
		about: "Read a page as the window shows it: its settings and lists in words, with what is wrong, why something can't be changed now, and what each button does.",
		needs: []string{"page"}, takes: map[string]any{"page": about("string", "The slug of a page, such as sound.")},
	},
	{
		name: "search", reads: true, call: asks("search", map[string]string{"key": "words"}),
		about: "Search as the window does: for pages, settings, and the things of this machine, such as apps, services, devices and shortcuts. Each result has its place: the page, and the key of the setting or list there.",
		needs: []string{"words"}, takes: map[string]any{"words": word},
	},
	{
		name: "history", reads: true, call: history,
		about: "How a reading went over the last hours, or which values a setting had, for those that are recorded. Each of the points is when that begins, the average, the lowest and the highest. All times are Unix milliseconds.",
		needs: []string{"name"},
		takes: map[string]any{
			"name": word, "hours": about("number", "How far back, 24 if left out."), "points": about("integer", "In how many steps, 24 if left out."),
		},
	},
	{
		name: "set", call: asks("metrics.set", map[string]string{"key": "name", "value": "value"}),
		about: "Change one setting. It answers once the machine has the new value, with the change. " + onTrial,
		needs: []string{"name", "value"},
		takes: map[string]any{"name": word, "value": map[string]any{"type": []string{"string", "number", "boolean"}}},
	},
	{
		name: "run", destroys: true, call: asks("actions.run", map[string]string{"key": "action", "value": "with"}),
		about: "Run an action, such as pairing a device or changing a control of a display. " +
			"One that takes id and to has them from its table: the id of a row, and a value as text: a number from low to high, on or off, or the value of one of its options. A row that is locked says what has to be changed first. " + onTrial,
		needs: []string{"action"},
		takes: map[string]any{"action": word, "with": about("object", "What the action takes, by name.")},
	},
	{
		name: "changes", reads: true, call: changes,
		about: "List the latest changes that anybody made through Atmos, and whether each can be undone or redone.",
		takes: map[string]any{"most": about("integer", "How many, 20 if left out.")},
	},
	{
		name: "undo", call: asks("changes.undo", byID),
		about: "Undo a change by its id, or the last one. Of several changes to the same thing, the last has to be undone first.",
		takes: map[string]any{"id": word},
	},
	{
		name: "redo", call: asks("changes.redo", byID),
		about: "Make a change again that was undone, by its id, or the last one. Only possible until something else is changed.",
		takes: map[string]any{"id": word},
	},
	{
		name: "keep", call: asks("changes.keep", byID),
		about: "Keep a change that is on trial, by its id, or the one that would be undone first. Only call it after the user has said that they can still see and use the machine.",
		takes: map[string]any{"id": word},
	},
}

var byID = map[string]string{"key": "id"}

var word = map[string]any{"type": "string"}

func about(kind, what string) map[string]any {
	return map[string]any{"type": kind, "description": what}
}

// shown is the tool as the protocol has it.
func (t tool) shown() map[string]any {
	takes := t.takes
	if takes == nil {
		takes = map[string]any{}
	}
	schema := map[string]any{"type": "object", "properties": takes}
	if t.needs != nil {
		schema["required"] = t.needs
	}
	return map[string]any{
		"name": t.name, "description": t.about, "inputSchema": schema,
		"annotations": map[string]any{"readOnlyHint": t.reads, "destructiveHint": t.destroys},
	}
}
