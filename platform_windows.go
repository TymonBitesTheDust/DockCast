//go:build windows

package main

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"unsafe"
)

var (
	user32                   = syscall.NewLazyDLL("user32.dll")
	procMessageBoxW          = user32.NewProc("MessageBoxW")
	shell32                  = syscall.NewLazyDLL("shell32.dll")
	procSHGetKnownFolderPath = shell32.NewProc("SHGetKnownFolderPath")
	ole32                    = syscall.NewLazyDLL("ole32.dll")
	procCoTaskMemFree        = ole32.NewProc("CoTaskMemFree")
)

type processWaiter interface {
	Wait() (*os.ProcessState, error)
}

const (
	mbIconError = 0x10
	mbIconInfo  = 0x40
	mbTopmost   = 0x40000
)

func messageBox(text string, flags uintptr) {
	t, _ := syscall.UTF16PtrFromString(appName)
	m, _ := syscall.UTF16PtrFromString(text)
	procMessageBoxW.Call(0, uintptr(unsafe.Pointer(m)), uintptr(unsafe.Pointer(t)), flags)
}

func showError(text string) { messageBox(text, mbIconError|mbTopmost) }
func showInfo(text string)  { messageBox(text, mbIconInfo|mbTopmost) }

type guid struct {
	d1     uint32
	d2, d3 uint16
	d4     [8]byte
}

var (
	folderPictures = guid{0x33E28130, 0x4E1E, 0x4676, [8]byte{0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB}}
	folderVideos   = guid{0x18989B1D, 0x99B5, 0x455B, [8]byte{0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC}}
)

func knownFolder(id *guid) string {
	if procSHGetKnownFolderPath.Find() != nil {
		return ""
	}
	var p *uint16
	r, _, _ := procSHGetKnownFolderPath.Call(uintptr(unsafe.Pointer(id)), 0, 0, uintptr(unsafe.Pointer(&p)))
	if r != 0 || p == nil {
		return ""
	}
	defer procCoTaskMemFree.Call(uintptr(unsafe.Pointer(p)))
	n := 0
	for ptr := unsafe.Pointer(p); *(*uint16)(ptr) != 0; n++ {
		ptr = unsafe.Add(ptr, 2)
	}
	return syscall.UTF16ToString(unsafe.Slice(p, n))
}

func picturesDir() string {
	if d := knownFolder(&folderPictures); d != "" {
		return d
	}
	return filepath.Join(os.Getenv("USERPROFILE"), "Pictures")
}

func videosDir() string {
	if d := knownFolder(&folderVideos); d != "" {
		return d
	}
	return filepath.Join(os.Getenv("USERPROFILE"), "Videos")
}

// findBrowsers lists installed Chromium browsers, Edge first (it ships with Windows 10/11).
func findBrowsers() []string {
	type loc struct{ env, rel string }
	locs := []loc{
		{"ProgramFiles(x86)", `Microsoft\Edge\Application\msedge.exe`},
		{"ProgramFiles", `Microsoft\Edge\Application\msedge.exe`},
		{"LOCALAPPDATA", `Microsoft\Edge\Application\msedge.exe`},
		{"ProgramFiles", `Google\Chrome\Application\chrome.exe`},
		{"ProgramFiles(x86)", `Google\Chrome\Application\chrome.exe`},
		{"LOCALAPPDATA", `Google\Chrome\Application\chrome.exe`},
		{"ProgramFiles", `BraveSoftware\Brave-Browser\Application\brave.exe`},
		{"LOCALAPPDATA", `BraveSoftware\Brave-Browser\Application\brave.exe`},
	}
	var out []string
	seen := map[string]bool{}
	for _, l := range locs {
		base := os.Getenv(l.env)
		if base == "" {
			continue
		}
		p := filepath.Join(base, l.rel)
		if fi, err := os.Stat(p); err == nil && !fi.IsDir() && !seen[p] {
			seen[p] = true
			out = append(out, p)
		}
	}
	return out
}

func launchBrowser(url, profileDir string) (processWaiter, error) {
	browsers := findBrowsers()
	if len(browsers) == 0 {
		return nil, errors.New("no Chromium browser found")
	}
	args := []string{
		"--app=" + url,
		"--user-data-dir=" + profileDir,
		"--no-first-run",
		"--no-default-browser-check",
		"--disable-background-mode",
		"--autoplay-policy=no-user-gesture-required",
		"--window-size=1280,800",
		"--disable-features=Translate",
	}
	var lastErr error
	for _, b := range browsers {
		cmd := exec.Command(b, args...)
		if err := cmd.Start(); err != nil {
			lastErr = err
			continue
		}
		return cmd.Process, nil
	}
	return nil, lastErr
}

func openDefault(url string) {
	exec.Command("rundll32.exe", "url.dll,FileProtocolHandler", url).Start()
}

func openFolder(dir string) {
	exec.Command("explorer.exe", dir).Start()
}
