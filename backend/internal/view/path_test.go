package view

import "testing"

func TestAPathIsTypedWhereTheDesktopHasNoDialog(t *testing.T) {
	const why = "The desktop's file picker didn't open. Enter "
	for _, c := range []struct {
		file            File
		body, now, says string
	}{
		{File{Kind: "folder", From: "/shots", Into: "value"}, why + "the path of a folder, for example `~/Pictures`.", "/shots", "Change"},
		{File{Kind: "open", Into: "file"}, why + "the path of the file.", "", "Use file"},
		{File{Kind: "open", Endings: []string{"md"}, Into: "file"}, why + "the path of a .md file, for example `~/example.md`.", "", "Use file"},
		{
			File{Kind: "open", Endings: []string{"png", "jpg", "webp"}, Into: "file"},
			why + "the path of a .png, .jpg, or .webp file, for example `~/example.png`.", "", "Use file",
		},
		{File{Kind: "save", Name: "a.md", Into: "file"}, why + "where to save the file.", "~/a.md", "Save"},
	} {
		got := c.file.ByPath()
		if f := got.Fields[0]; got.Body != c.body || f.Now != c.now || got.Button != c.says || f.Name != c.file.Into {
			t.Errorf("%+v asks %+v", c.file, got)
		}
	}
}
