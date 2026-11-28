//go:build !windows

// Non-Windows stubs so the server can be built and tested on Linux/macOS.
package main

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
)

type processWaiter interface {
	Wait() (*os.ProcessState, error)
}

func showError(text string) { fmt.Fprintln(os.Stderr, "DockCast error:", text) }
func showInfo(text string)  { fmt.Println(text) }

func home() string { h, _ := os.UserHomeDir(); return h }

func picturesDir() string { return filepath.Join(home(), "Pictures") }
func videosDir() string   { return filepath.Join(home(), "Videos") }

func launchBrowser(url, profileDir string) (processWaiter, error) {
	for _, b := range []string{"microsoft-edge", "google-chrome", "chromium", "chromium-browser"} {
		if p, err := exec.LookPath(b); err == nil {
			cmd := exec.Command(p, "--app="+url, "--user-data-dir="+profileDir, "--no-first-run",
				"--no-default-browser-check", "--autoplay-policy=no-user-gesture-required", "--window-size=1280,800")
			if err := cmd.Start(); err == nil {
				return cmd.Process, nil
			}
		}
	}
	return nil, errors.New("no Chromium browser found")
}

func openDefault(url string) { exec.Command("xdg-open", url).Start() }
func openFolder(dir string)  { exec.Command("xdg-open", dir).Start() }
