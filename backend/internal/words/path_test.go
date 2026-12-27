package words

import "testing"

func TestTheHomeFolderIsATilde(t *testing.T) {
	for _, home := range []string{"/home/me", "/home/me/"} {
		for path, want := range map[string]string{
			"/home/me/Shots":    "~/Shots",
			"/home/me":          "~",
			"/home/mercy/Shots": "/home/mercy/Shots",
			"/mnt/home/me":      "/mnt/home/me",
		} {
			if got := Path(path, home); got != want {
				t.Errorf("Path(%q, %q) = %q, want %q", path, home, got, want)
			}
		}
	}
	for home, want := range map[string]string{"": "/srv", "/": "/srv"} {
		if got := Path("/srv", home); got != want {
			t.Errorf("Path(/srv, %q) = %q, want %q", home, got, want)
		}
	}
}
