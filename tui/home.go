package main

import (
	"strings"

	tea "github.com/charmbracelet/bubbletea"
)

var homeSteps = []stepDef{
	{"Write ISO", "Write a bootable image to USB or VM disk"},
	{"Download", "Download from Microsoft servers"},
	{"Multi-boot", "Plan a Ventoy-style multi-boot drive"},
	{"Verify", "SHA-256 integrity verification"},
	{"Safety", "Assess drive risk before writing"},
	{"Benchmark", "Test SIMD hash performance"},
}

type homeModel struct {
	cursor   int
	items    []menuItem
	selected screen
}

type menuItem struct {
	label string
	desc  string
}

func newHomeModel() homeModel {
	return homeModel{
		items: []menuItem{
			{"Write ISO to USB", "Write a bootable image to USB or VM disk"},
			{"Download Windows ISO", "Download from Microsoft servers"},
			{"Multi-boot USB", "Plan a Ventoy-style multi-boot drive"},
			{"Verify ISO checksum", "SHA-256 integrity verification"},
			{"Drive safety check", "Assess drive risk before writing"},
			{"SHA-256 benchmark", "Test SIMD hash performance"},
		},
	}
}

func (m homeModel) Init() tea.Cmd { return nil }

func (m homeModel) Update(msg tea.Msg) (homeModel, tea.Cmd) {
	switch msg := msg.(type) {
	case tea.KeyMsg:
		switch msg.String() {
		case "up", "k":
			if m.cursor > 0 {
				m.cursor--
			}
		case "down", "j":
			if m.cursor < len(m.items)-1 {
				m.cursor++
			}
		case "enter":
			switch m.cursor {
			case 0:
				m.selected = screenWrite
			case 1:
				m.selected = screenDownload
			case 2:
				m.selected = screenMultiboot
			case 3:
				m.selected = screenVerify
			case 4:
				m.selected = screenSafety
			case 5:
				m.selected = screenBenchmark
			}
		case "q":
			return m, tea.Quit
		}
	}
	return m, nil
}

func (m homeModel) viewContent() string {
	previews := []func() string{
		previewWrite,
		previewDownload,
		previewMultiboot,
		previewVerify,
		previewSafety,
		previewBenchmark,
	}
	if m.cursor < len(previews) {
		return previews[m.cursor]()
	}
	return ""
}

func (m homeModel) View() string {
	return m.viewContent()
}

func previewWrite() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Write a bootable image to USB drive or VM disk image.") + "\n\n")
	rows := [][2]string{
		{"Schemes", "GPT (UEFI) and MBR (Legacy BIOS)"},
		{"Filesystems", "FAT32 (>32 GB), NTFS"},
		{"VM formats", "VHD, VMDK, QCOW2, VHDX, raw"},
		{"Win11", "Bypass TPM, Secure Boot, RAM, MS account"},
		{"Secure Boot", "UEFI:NTFS (Windows) + shim/MOK (multi-boot)"},
	}
	for _, r := range rows {
		b.WriteString(pad(2) + sKey.Render(r[0]) + pad(14-len(r[0])) + sBody.Render(r[1]) + "\n")
	}
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("sudo avvio write win11.iso /dev/sdX --scheme gpt"))
	return b.String()
}

func previewDownload() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Download Windows ISOs directly from Microsoft.") + "\n\n")
	rows := [][2]string{
		{"Editions", "Windows 11, Windows 10"},
		{"Arch", "x64, arm64"},
		{"Languages", "All Microsoft-supported locales"},
		{"Resume", "HTTP range requests for interrupted downloads"},
	}
	for _, r := range rows {
		b.WriteString(pad(2) + sKey.Render(r[0]) + pad(14-len(r[0])) + sBody.Render(r[1]) + "\n")
	}
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("avvio download --edition win11 --lang English"))
	return b.String()
}

func previewMultiboot() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Create Ventoy-style multi-boot drives with multiple ISOs.") + "\n\n")
	rows := [][2]string{
		{"Layout", "GRUB + ISO loopback scan"},
		{"Partitions", "EFI + boot + data"},
		{"Boot", "UEFI Secure Boot via shim + MOK enrollment"},
	}
	for _, r := range rows {
		b.WriteString(pad(2) + sKey.Render(r[0]) + pad(14-len(r[0])) + sBody.Render(r[1]) + "\n")
	}
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("avvio multiboot plan --iso-dir ./isos --scheme gpt"))
	return b.String()
}

func previewVerify() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Verify ISO integrity with hardware-accelerated SHA-256.") + "\n\n")
	rows := [][2]string{
		{"Backends", "SHA-NI, AVX2, AVX-512, NEON SHA2, scalar"},
		{"Speed", "2.7 GB/s on Apple Silicon (6.5x vs scalar)"},
		{"Usage", "Paste the hash from the download page"},
	}
	for _, r := range rows {
		b.WriteString(pad(2) + sKey.Render(r[0]) + pad(14-len(r[0])) + sBody.Render(r[1]) + "\n")
	}
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("avvio verify alpine.iso --sha256 e5a5b9f..."))
	return b.String()
}

func previewSafety() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Assess whether a drive is safe to overwrite.") + "\n\n")
	b.WriteString(pad(2) + sOK.Render("· ") + sBody.Render("Safe — removable, no partitions, right size") + "\n")
	b.WriteString(pad(2) + sWarn.Render("! ") + sBody.Render("Caution — has partitions, large drive") + "\n")
	b.WriteString(pad(2) + sNo.Render("x ") + sBody.Render("Dangerous — system disk, root filesystem") + "\n")
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("avvio safety /dev/sdb --iso win11.iso"))
	return b.String()
}

func previewBenchmark() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Test every available SHA-256 and block copy backend.") + "\n\n")
	rows := [][2]string{
		{"Hash", "SHA-NI, AVX2, AVX-512, NEON SHA2, scalar"},
		{"Copy", "AVX2 non-temporal, NEON, memcpy"},
		{"Output", "Throughput, speedup, CPU feature flags"},
	}
	for _, r := range rows {
		b.WriteString(pad(2) + sKey.Render(r[0]) + pad(14-len(r[0])) + sBody.Render(r[1]) + "\n")
	}
	b.WriteString("\n" + sSub.Render("Run:  ") + sAccent.Render("avvio benchmark --size-mb 256"))
	return b.String()
}
