package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os/exec"
	"regexp"
	"strconv"
	"strings"
)

func avvioBin() string {
	candidates := []string{
		"../target/release/avvio",
		"../target/debug/avvio",
		"./avvio",
	}
	for _, p := range candidates {
		if _, err := exec.LookPath(p); err == nil {
			return p
		}
	}
	return "avvio"
}

func getIsoInfo(path string) (*IsoInfo, error) {
	cmd := exec.Command(avvioBin(), "info", "--json", path)
	out, err := cmd.Output()
	if err != nil {
		if ee, ok := err.(*exec.ExitError); ok {
			return nil, fmt.Errorf("%s", strings.TrimSpace(string(ee.Stderr)))
		}
		return nil, fmt.Errorf("avvio info: %w", err)
	}
	var info IsoInfo
	if err := json.Unmarshal(out, &info); err != nil {
		return nil, fmt.Errorf("parse info: %w", err)
	}
	return &info, nil
}

func getDevices() ([]BlockDevice, error) {
	cmd := exec.Command(avvioBin(), "devices", "--json")
	out, err := cmd.Output()
	if err != nil {
		if ee, ok := err.(*exec.ExitError); ok {
			return nil, fmt.Errorf("%s", strings.TrimSpace(string(ee.Stderr)))
		}
		return nil, fmt.Errorf("avvio devices: %w", err)
	}
	var devices []BlockDevice
	if err := json.Unmarshal(out, &devices); err != nil {
		return nil, fmt.Errorf("parse devices: %w", err)
	}
	return devices, nil
}

var progressRe = regexp.MustCompile(`(\d+)%`)

type writeResult struct {
	output string
	err    error
}

func runVerify(isoPath, hash string, doneCh chan<- writeResult) {
	cmd := exec.Command(avvioBin(), "verify", isoPath, "--sha256", hash)
	out, err := cmd.CombinedOutput()
	doneCh <- writeResult{output: string(out), err: err}
}

func runWriteFull(isoPath, target, scheme string, bypass, ms2023, force bool, imageSizeGB int, format string, progressCh chan<- float64, doneCh chan<- writeResult) {
	args := []string{"write", "--scheme", scheme, isoPath, target}
	if bypass {
		args = append(args, "--win11-bypass")
	}
	if ms2023 {
		args = append(args, "--ms2023-bootloaders")
	}
	if force {
		args = append(args, "--force")
	}
	if imageSizeGB > 0 {
		args = append(args, "--image-size-gb", fmt.Sprint(imageSizeGB))
	}
	if format != "" && format != "raw" {
		args = append(args, "--format", format)
	}

	cmd := exec.Command(avvioBin(), args...)
	stderr, err := cmd.StderrPipe()
	if err != nil {
		doneCh <- writeResult{err: err}
		return
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		doneCh <- writeResult{err: err}
		return
	}

	if err := cmd.Start(); err != nil {
		doneCh <- writeResult{err: err}
		return
	}

	go func() {
		scanner := bufio.NewScanner(stderr)
		scanner.Split(scanCarriageReturn)
		for scanner.Scan() {
			line := scanner.Text()
			matches := progressRe.FindStringSubmatch(line)
			if len(matches) >= 2 {
				if pct, err := strconv.ParseFloat(matches[1], 64); err == nil {
					progressCh <- pct / 100.0
				}
			}
		}
	}()

	var outputBuf strings.Builder
	io.Copy(&outputBuf, stdout)

	err = cmd.Wait()
	doneCh <- writeResult{output: outputBuf.String(), err: err}
}

func getSafety(devicePath, isoPath string) (*DriveRisk, error) {
	args := []string{"safety", "--json", devicePath}
	if isoPath != "" {
		args = append(args, "--iso", isoPath)
	}
	cmd := exec.Command(avvioBin(), args...)
	out, err := cmd.Output()
	if err != nil {
		if ee, ok := err.(*exec.ExitError); ok {
			return nil, fmt.Errorf("%s", strings.TrimSpace(string(ee.Stderr)))
		}
		return nil, fmt.Errorf("avvio safety: %w", err)
	}
	var risk DriveRisk
	if err := json.Unmarshal(out, &risk); err != nil {
		return nil, fmt.Errorf("parse safety: %w", err)
	}
	return &risk, nil
}

func runBenchmark(sizeMB int, doneCh chan<- writeResult) {
	cmd := exec.Command(avvioBin(), "benchmark", "--size-mb", fmt.Sprint(sizeMB))
	out, err := cmd.CombinedOutput()
	doneCh <- writeResult{output: string(out), err: err}
}

func getMultibootPlan(isoDir, scheme string) (*MultiBootPlan, error) {
	cmd := exec.Command(avvioBin(), "multiboot", "plan", "--json", "--scheme", scheme, "--iso-dir", isoDir)
	out, err := cmd.Output()
	if err != nil {
		if ee, ok := err.(*exec.ExitError); ok {
			return nil, fmt.Errorf("%s", strings.TrimSpace(string(ee.Stderr)))
		}
		return nil, fmt.Errorf("avvio multiboot plan: %w", err)
	}
	var plan MultiBootPlan
	if err := json.Unmarshal(out, &plan); err != nil {
		return nil, fmt.Errorf("parse multiboot plan: %w", err)
	}
	return &plan, nil
}

func runDownload(edition, lang, arch, outputDir string, progressCh chan<- float64, doneCh chan<- writeResult) {
	args := []string{"download", "--edition", edition, "--lang", lang, "--arch", arch, "--output", outputDir}
	cmd := exec.Command(avvioBin(), args...)
	stderr, err := cmd.StderrPipe()
	if err != nil {
		doneCh <- writeResult{err: err}
		return
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		doneCh <- writeResult{err: err}
		return
	}

	if err := cmd.Start(); err != nil {
		doneCh <- writeResult{err: err}
		return
	}

	go func() {
		scanner := bufio.NewScanner(stderr)
		scanner.Split(scanCarriageReturn)
		for scanner.Scan() {
			line := scanner.Text()
			matches := progressRe.FindStringSubmatch(line)
			if len(matches) >= 2 {
				if pct, err := strconv.ParseFloat(matches[1], 64); err == nil {
					progressCh <- pct / 100.0
				}
			}
		}
	}()

	var outputBuf strings.Builder
	io.Copy(&outputBuf, stdout)

	err = cmd.Wait()
	doneCh <- writeResult{output: outputBuf.String(), err: err}
}

func getLanguages(edition, arch string) ([]string, error) {
	cmd := exec.Command(avvioBin(), "download", "--list-languages", "--edition", edition, "--arch", arch)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return nil, fmt.Errorf("list languages: %w", err)
	}
	var langs []string
	for _, line := range strings.Split(string(out), "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "Available") || strings.HasPrefix(line, "Fetching") || line == "" {
			continue
		}
		parts := strings.SplitN(line, " — ", 2)
		if len(parts) >= 1 {
			langs = append(langs, strings.TrimSpace(parts[0]))
		}
	}
	return langs, nil
}

func scanCarriageReturn(data []byte, atEOF bool) (advance int, token []byte, err error) {
	if atEOF && len(data) == 0 {
		return 0, nil, nil
	}
	for i := 0; i < len(data); i++ {
		if data[i] == '\r' || data[i] == '\n' {
			return i + 1, data[:i], nil
		}
	}
	if atEOF {
		return len(data), data, nil
	}
	return 0, nil, nil
}
