package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

type discoveredISO struct {
	Path string
	Name string
	Size int64
	Dir  string
}

type scanDoneMsg struct {
	isos []discoveredISO
}

func scanForISOs() []discoveredISO {
	dirs := scanDirs()
	var results []discoveredISO
	seen := make(map[string]bool)

	for _, dir := range dirs {
		entries, err := os.ReadDir(dir)
		if err != nil {
			continue
		}
		for _, e := range entries {
			if e.IsDir() {
				continue
			}
			name := e.Name()
			lower := strings.ToLower(name)
			if !strings.HasSuffix(lower, ".iso") && !strings.HasSuffix(lower, ".img") {
				continue
			}
			full := filepath.Join(dir, name)
			abs, err := filepath.Abs(full)
			if err != nil {
				abs = full
			}
			if seen[abs] {
				continue
			}
			seen[abs] = true
			info, _ := e.Info()
			var size int64
			if info != nil {
				size = info.Size()
			}
			results = append(results, discoveredISO{
				Path: abs,
				Name: name,
				Size: size,
				Dir:  shortenDir(dir),
			})
		}
	}
	return results
}

func scanDirs() []string {
	home, _ := os.UserHomeDir()
	candidates := []string{
		filepath.Join(home, "Downloads"),
		filepath.Join(home, "Desktop"),
		"/tmp",
	}
	if cwd, err := os.Getwd(); err == nil {
		candidates = append(candidates, cwd)
	}

	seen := make(map[string]bool)
	var dirs []string
	for _, d := range candidates {
		abs, err := filepath.Abs(d)
		if err != nil {
			abs = d
		}
		if seen[abs] {
			continue
		}
		seen[abs] = true
		if info, err := os.Stat(abs); err == nil && info.IsDir() {
			dirs = append(dirs, abs)
		}
	}
	return dirs
}

func shortenDir(dir string) string {
	home, _ := os.UserHomeDir()
	if home != "" && strings.HasPrefix(dir, home) {
		return "~" + dir[len(home):]
	}
	return dir
}

func cleanPastedPath(input string) string {
	s := strings.TrimSpace(input)
	if len(s) >= 2 {
		if (s[0] == '"' && s[len(s)-1] == '"') || (s[0] == '\'' && s[len(s)-1] == '\'') {
			s = s[1 : len(s)-1]
		}
	}
	s = strings.TrimPrefix(s, "file://")
	s = strings.ReplaceAll(s, "\\ ", " ")
	if strings.HasPrefix(s, "~/") {
		home, _ := os.UserHomeDir()
		if home != "" {
			s = filepath.Join(home, s[2:])
		}
	}
	return s
}

func formatFileSize(bytes int64) string {
	gb := float64(bytes) / (1024 * 1024 * 1024)
	if gb >= 1 {
		return fmt.Sprintf("%.1f GB", gb)
	}
	mb := float64(bytes) / (1024 * 1024)
	if mb >= 1 {
		return fmt.Sprintf("%.0f MB", mb)
	}
	kb := float64(bytes) / 1024
	return fmt.Sprintf("%.0f KB", kb)
}
