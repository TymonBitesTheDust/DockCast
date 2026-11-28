// DockCast: shows any HDMI device (Nintendo Switch / Switch 2, Samsung Galaxy phones and tablets,
// consoles, cameras...) through a USB HDMI capture card, in its own window.
//
// The exe embeds the DockCast web viewer, serves it on 127.0.0.1 only, and opens it in a
// chromeless Microsoft Edge / Chrome "app" window with its own profile, so camera and
// microphone permission (the capture card) is remembered between launches.
// It also saves screenshots to Pictures\DockCast and recordings to Videos\DockCast.
package main

import (
	"crypto/rand"
	"crypto/subtle"
	"embed"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

//go:embed web/index.html web/icon.png
var webFS embed.FS

const (
	appName  = "DockCast"
	version  = "1.2.0"
	basePort = 47800 // fixed port range keeps the page origin (and its saved permission) stable
)

const usage = `DockCast ` + version + `

Shows any HDMI device on this PC through a USB capture card:
Nintendo Switch and Switch 2, Samsung Galaxy phones and tablets, consoles, cameras.

Options:
  --reset        Forget saved camera/microphone permissions and window settings
  --no-browser   Only start the local server and print its address
  --version      Show the version number
  --help         Show this message`

type session struct {
	Port  int    `json:"port"`
	Token string `json:"token"`
}

type app struct {
	token     string
	port      int
	page      []byte
	icon      []byte
	shotsDir  string
	videosDir string

	mu        sync.Mutex
	started   time.Time
	lastAlive time.Time
	everAlive bool
	byeAt     time.Time
	recs      map[string]*recording

	quit     chan struct{}
	quitOnce sync.Once
}

type recording struct {
	f    *os.File
	path string
}

func main() {
	reset, noBrowser := false, false
	for _, a := range os.Args[1:] {
		switch strings.ToLower(strings.TrimLeft(a, "-/")) {
		case "reset":
			reset = true
		case "no-browser", "nobrowser":
			noBrowser = true
		case "help", "h", "?":
			showInfo(usage)
			return
		case "version", "v":
			showInfo(appName + " " + version)
			return
		}
	}

	dataDir := appDataDir()
	if err := os.MkdirAll(dataDir, 0o755); err != nil {
		showError("Couldn't create " + dataDir + "\n\n" + err.Error())
		return
	}
	profileDir := filepath.Join(dataDir, "browser")

	// Already running? Open another window on the running instance instead.
	if s, ok := readSession(dataDir); ok && pingOK(s.Port) {
		if reset {
			showInfo("Close every DockCast window first, then run DockCast.exe --reset again.")
			return
		}
		url := appURL(s.Port, s.Token)
		if _, err := launchBrowser(url, profileDir); err != nil {
			openDefault(url)
		}
		return
	}
	if reset {
		if err := os.RemoveAll(profileDir); err != nil {
			showError("Couldn't reset DockCast settings:\n\n" + err.Error())
			return
		}
	}

	ln, port, err := listen()
	if err != nil {
		showError("DockCast couldn't start its local server:\n\n" + err.Error())
		return
	}

	page, _ := webFS.ReadFile("web/index.html")
	icon, _ := webFS.ReadFile("web/icon.png")
	page = []byte(strings.Replace(string(page), "<!--HOST_ICON-->",
		`<link rel="icon" type="image/png" sizes="256x256" href="/icon.png">`, 1))

	a := &app{
		token:     randomHex(16),
		port:      port,
		page:      page,
		icon:      icon,
		shotsDir:  filepath.Join(picturesDir(), appName),
		videosDir: filepath.Join(videosDir(), appName),
		started:   time.Now(),
		recs:      map[string]*recording{},
		quit:      make(chan struct{}),
	}
	writeSession(dataDir, session{Port: port, Token: a.token})
	defer os.Remove(filepath.Join(dataDir, "session.json"))

	srv := &http.Server{Handler: a.routes(), ReadHeaderTimeout: 10 * time.Second}
	go srv.Serve(ln)

	url := appURL(port, a.token)
	var proc processWaiter
	if noBrowser {
		fmt.Println("DockCast is running at", url)
		fmt.Println("It closes when that page is closed.")
	} else if proc, err = launchBrowser(url, profileDir); err != nil {
		// No Edge/Chrome found: fall back to the default browser.
		openDefault(url)
		proc = nil
	}
	go a.lifecycle(proc)
	<-a.quit

	a.mu.Lock()
	for _, r := range a.recs {
		r.f.Close()
	}
	a.mu.Unlock()
	srv.Close()
}

// lifecycle decides when to exit: when the DockCast window has gone away.
func (a *app) lifecycle(proc processWaiter) {
	var procEnded time.Time
	done := make(chan struct{})
	if proc != nil {
		go func() { proc.Wait(); close(done) }()
	}
	tick := time.NewTicker(time.Second)
	defer tick.Stop()
	for range tick.C {
		select {
		case <-done:
			if procEnded.IsZero() {
				procEnded = time.Now()
			}
		default:
		}
		now := time.Now()
		a.mu.Lock()
		last, ever, bye, recording := a.lastAlive, a.everAlive, a.byeAt, len(a.recs) > 0
		a.mu.Unlock()

		switch {
		// The page said goodbye and didn't come back (not a reload).
		case !bye.IsZero() && last.Before(bye) && now.Sub(bye) > 4*time.Second:
			a.stop()
		// Our own browser window closed (it ran a while, so it wasn't a hand-off to an existing one).
		case !procEnded.IsZero() && procEnded.Sub(a.started) > 5*time.Second && now.Sub(last) > 6*time.Second:
			a.stop()
		// Page vanished without a goodbye (crash, killed). Generous so throttled background tabs survive.
		case ever && !recording && now.Sub(last) > 150*time.Second:
			a.stop()
		// Window never showed up.
		case !ever && now.Sub(a.started) > 90*time.Second:
			showError("The DockCast window didn't open.\n\nMake sure Microsoft Edge or Google Chrome is installed, then try again.")
			a.stop()
		}
	}
}

func (a *app) stop() { a.quitOnce.Do(func() { close(a.quit) }) }

// ---------------------------------------------------------------- HTTP

func (a *app) routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("X-Content-Type-Options", "nosniff")
		w.Header().Set("Referrer-Policy", "no-referrer")
		w.Write(a.page)
	})
	mux.HandleFunc("GET /icon.png", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "image/png")
		w.Write(a.icon)
	})
	mux.HandleFunc("GET /api/ping", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]string{"app": "dockcast", "version": version})
	})
	mux.HandleFunc("POST /api/alive", a.auth(func(w http.ResponseWriter, r *http.Request) {
		a.mu.Lock()
		a.lastAlive, a.everAlive = time.Now(), true
		a.mu.Unlock()
		writeJSON(w, map[string]bool{"ok": true})
	}))
	mux.HandleFunc("/api/bye", a.auth(func(w http.ResponseWriter, r *http.Request) {
		a.mu.Lock()
		a.byeAt = time.Now()
		a.mu.Unlock()
		w.WriteHeader(http.StatusNoContent)
	}))
	mux.HandleFunc("POST /api/save", a.auth(func(w http.ResponseWriter, r *http.Request) {
		name, ok := cleanName(r.URL.Query().Get("name"), ".png")
		if !ok {
			http.Error(w, "bad name", http.StatusBadRequest)
			return
		}
		path, f, err := createUnique(a.shotsDir, name)
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		_, err = io.Copy(f, http.MaxBytesReader(w, r.Body, 256<<20))
		f.Close()
		if err != nil {
			os.Remove(path)
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		writeJSON(w, map[string]string{"dir": friendlyDir(a.shotsDir), "path": path})
	}))
	mux.HandleFunc("POST /api/rec/start", a.auth(func(w http.ResponseWriter, r *http.Request) {
		name, ok := cleanName(r.URL.Query().Get("name"), ".mp4", ".webm")
		if !ok {
			http.Error(w, "bad name", http.StatusBadRequest)
			return
		}
		path, f, err := createUnique(a.videosDir, name)
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		id := randomHex(8)
		a.mu.Lock()
		a.recs[id] = &recording{f: f, path: path}
		a.mu.Unlock()
		writeJSON(w, map[string]string{"id": id, "dir": friendlyDir(a.videosDir)})
	}))
	mux.HandleFunc("POST /api/rec/chunk", a.auth(func(w http.ResponseWriter, r *http.Request) {
		a.mu.Lock()
		rec := a.recs[r.URL.Query().Get("id")]
		a.mu.Unlock()
		if rec == nil {
			http.Error(w, "no such recording", http.StatusNotFound)
			return
		}
		if _, err := io.Copy(rec.f, http.MaxBytesReader(w, r.Body, 512<<20)); err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		writeJSON(w, map[string]bool{"ok": true})
	}))
	mux.HandleFunc("POST /api/rec/stop", a.auth(func(w http.ResponseWriter, r *http.Request) {
		id := r.URL.Query().Get("id")
		a.mu.Lock()
		rec := a.recs[id]
		delete(a.recs, id)
		a.mu.Unlock()
		if rec == nil {
			http.Error(w, "no such recording", http.StatusNotFound)
			return
		}
		if err := rec.f.Close(); err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		writeJSON(w, map[string]string{"dir": friendlyDir(a.videosDir), "path": rec.path})
	}))
	mux.HandleFunc("POST /api/open", a.auth(func(w http.ResponseWriter, r *http.Request) {
		dir := a.shotsDir
		if r.URL.Query().Get("what") == "videos" {
			dir = a.videosDir
		}
		os.MkdirAll(dir, 0o755)
		openFolder(dir)
		writeJSON(w, map[string]bool{"ok": true})
	}))
	return a.guard(mux)
}

// guard rejects requests that don't come from our own page (DNS rebinding, other websites).
func (a *app) guard(next http.Handler) http.Handler {
	hosts := map[string]bool{
		fmt.Sprintf("127.0.0.1:%d", a.port): true,
		fmt.Sprintf("localhost:%d", a.port): true,
	}
	origin := fmt.Sprintf("http://127.0.0.1:%d", a.port)
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !hosts[r.Host] {
			http.Error(w, "forbidden", http.StatusForbidden)
			return
		}
		if o := r.Header.Get("Origin"); o != "" && o != origin && o != "null" && strings.HasPrefix(r.URL.Path, "/api/") && r.URL.Path != "/api/ping" {
			http.Error(w, "forbidden", http.StatusForbidden)
			return
		}
		next.ServeHTTP(w, r)
	})
}

func (a *app) auth(h http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		t := r.Header.Get("X-DockCast-Token")
		if t == "" {
			t = r.URL.Query().Get("t")
		}
		if subtle.ConstantTimeCompare([]byte(t), []byte(a.token)) != 1 {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		h(w, r)
	}
}

// ---------------------------------------------------------------- helpers

func listen() (net.Listener, int, error) {
	for p := basePort; p < basePort+10; p++ {
		if ln, err := net.Listen("tcp4", fmt.Sprintf("127.0.0.1:%d", p)); err == nil {
			return ln, p, nil
		}
	}
	ln, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		return nil, 0, err
	}
	return ln, ln.Addr().(*net.TCPAddr).Port, nil
}

func appURL(port int, token string) string {
	return fmt.Sprintf("http://127.0.0.1:%d/?t=%s", port, token)
}

func pingOK(port int) bool {
	c := &http.Client{Timeout: 800 * time.Millisecond, Transport: &http.Transport{Proxy: nil}}
	resp, err := c.Get(fmt.Sprintf("http://127.0.0.1:%d/api/ping", port))
	if err != nil {
		return false
	}
	defer resp.Body.Close()
	var v map[string]string
	return json.NewDecoder(resp.Body).Decode(&v) == nil && v["app"] == "dockcast"
}

func readSession(dir string) (session, bool) {
	var s session
	b, err := os.ReadFile(filepath.Join(dir, "session.json"))
	if err != nil || json.Unmarshal(b, &s) != nil || s.Port == 0 || s.Token == "" {
		return s, false
	}
	return s, true
}

func writeSession(dir string, s session) {
	b, _ := json.Marshal(s)
	os.WriteFile(filepath.Join(dir, "session.json"), b, 0o600)
}

func randomHex(n int) string {
	b := make([]byte, n)
	if _, err := rand.Read(b); err != nil {
		panic(err)
	}
	return hex.EncodeToString(b)
}

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	json.NewEncoder(w).Encode(v)
}

// cleanName keeps a safe file name with one of the allowed extensions.
func cleanName(name string, exts ...string) (string, bool) {
	name = filepath.Base(strings.ReplaceAll(name, `\`, "/"))
	var b strings.Builder
	for _, r := range name {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r >= '0' && r <= '9', r == ' ', r == '-', r == '_', r == '.', r == '(', r == ')':
			b.WriteRune(r)
		}
	}
	out := strings.TrimLeft(strings.TrimSpace(b.String()), ".")
	if len(out) > 120 {
		out = out[len(out)-120:]
	}
	lower := strings.ToLower(out)
	for _, e := range exts {
		if strings.HasSuffix(lower, e) && len(out) > len(e) {
			return out, true
		}
	}
	return "", false
}

func createUnique(dir, name string) (string, *os.File, error) {
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return "", nil, err
	}
	ext := filepath.Ext(name)
	stem := strings.TrimSuffix(name, ext)
	for i := 1; i < 1000; i++ {
		n := name
		if i > 1 {
			n = fmt.Sprintf("%s (%d)%s", stem, i, ext)
		}
		p := filepath.Join(dir, n)
		f, err := os.OpenFile(p, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o644)
		if err == nil {
			return p, f, nil
		}
		if !os.IsExist(err) {
			return "", nil, err
		}
	}
	return "", nil, fmt.Errorf("too many files named %s", name)
}

// friendlyDir turns C:\Users\me\OneDrive\Pictures\DockCast into Pictures\DockCast.
func friendlyDir(dir string) string {
	return filepath.Join(filepath.Base(filepath.Dir(dir)), filepath.Base(dir))
}

func appDataDir() string {
	base, err := os.UserCacheDir() // %LOCALAPPDATA% on Windows
	if err != nil || base == "" {
		base = os.TempDir()
	}
	return filepath.Join(base, appName)
}
