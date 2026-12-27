package words

import "testing"

// A drive has the size that is printed on it, and memory too, though they count differently.
func TestDrivesAndMemoryHaveTheSizeOnTheirLabel(t *testing.T) {
	for _, c := range []struct {
		got, want string
	}{
		{Storage(4_000_787_030_016), "4.0 TB"},
		{Storage(1_000_204_886_016), "1.0 TB"},
		{Storage(512_110_190_592), "512 GB"},
		{InMemory(16 * 1024 * 1024 * 1024), "16.0 GB"},
		{Whole(Storage(4_000_787_030_016)), "4 TB"},
		{Whole(Storage(2_143_281_152)), "2.1 GB"},
		{Whole(Storage(500_107_862_016)), "500 GB"},
	} {
		if c.got != c.want {
			t.Errorf("got %q, want %q", c.got, c.want)
		}
	}
}
