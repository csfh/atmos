package metrics

import (
	"fmt"
	"reflect"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Wine starts all processes of a Windows program alike. Only those that say so are parts of another.
func TestWindowsPrograms(t *testing.T) {
	root := t.TempDir()
	const shop, game = `C:\Shop\Shop.exe`, `C:\Shop\Game.exe`
	for _, p := range []aProcess{
		{pid: "9", name: "pv-adverb", parent: "1", exe: "/pv-adverb", line: "pv-adverb"},
		{pid: "10", name: "CrBrowserMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--from-launcher"},
		{pid: "11", name: "CrGpuMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"},
		{pid: "12", name: "CrRendererMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--log\x00--type=renderer"},
		{pid: "13", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game + "\x00-login"},
		{pid: "14", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game}, // opened twice
		{pid: "15", name: "CrGpuMain", parent: "9", exe: "/wine64-preloader", line: game + "\x00--type=gpu-process"},
		{pid: "16", name: "CrGpuMain", parent: "8", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"}, // of another Wine
		{pid: "17", name: "odd", parent: "9", exe: "/odd", line: shop + "\x00--type=gpu-process"},                  // not of Wine
	} {
		p.job, p.began = p.pid, "5"
		p.write(t, root)
	}
	h := metric.NewHost(root, time.Now())
	rows, err := new(workload).programs(h)
	if err != nil {
		t.Fatal(err)
	}
	got := map[any]string{}
	for _, row := range rows {
		got[row["pid"]] = fmt.Sprint(row["name"], " ", row["parts"])
	}
	want := map[any]string{
		"9": "pv-adverb 1", "10": "Shop.exe 3", "13": "Game.exe 1", "14": "Game.exe 1", "15": "Game.exe 1", "16": "Shop.exe 1", "17": "odd 1",
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
	for first, want := range map[string][]string{"10": {"11", "12"}, "11": nil, "13": nil, "9": nil} {
		if got := partsOf(h, first); !slices.Equal(got, want) {
			t.Errorf("the parts of %s are %v, not %v", first, got, want)
		}
	}
}
