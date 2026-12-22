package main

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/progress"
	"github.com/charmbracelet/bubbles/spinner"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

var writeSteps = []stepDef{
	{"ISO Path", "Select the ISO file to write"},
	{"Info", "ISO analysis results"},
	{"Target", "Choose where to write"},
	{"Scheme", "Partition table type"},
	{"Options", "Windows 11 and Secure Boot"},
	{"Confirm", "Review and confirm"},
	{"Write", "Writing to target"},
}

type writeStep int

const (
	writeStepIsoPath writeStep = iota
	writeStepLoading
	writeStepInfo
	writeStepTarget
	writeStepManualDevice
	writeStepImageSize
	writeStepFormat
	writeStepScheme
	writeStepBypass
	writeStepConfirm
	writeStepWriting
	writeStepDone
)

type isoInfoMsg struct {
	info *IsoInfo
	err  error
}

type devicesMsg struct {
	devices []BlockDevice
	err     error
}

type writeProgressMsg float64

type writeDoneMsg struct {
	output string
	err    error
}

type writeModel struct {
	step writeStep
	done bool

	isoInput    textinput.Model
	isoPath     string
	isoInfo     *IsoInfo
	loadSpinner spinner.Model
	loadErr     string

	devices   []BlockDevice
	devCursor int
	useImage  bool
	manualDev bool
	devInput  textinput.Model
	imgInput  textinput.Model
	imgSizeGB int

	scheme       string
	schemeCursor int

	imgFormat    ImageFormat
	formatCursor int

	bypass       bool
	ms2023       bool
	force        bool
	bypassCursor bypassField
	isWin11      bool

	prog        progress.Model
	progressPct float64
	progressCh  <-chan float64

	resultOutput string
	resultErr    string
}

func newWriteModel() writeModel {
	ti := textinput.New()
	ti.Placeholder = "/path/to/image.iso"
	ti.Focus()
	ti.CharLimit = 512
	ti.Width = 46
	ti.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	devTi := textinput.New()
	devTi.Placeholder = "/dev/sdX"
	devTi.CharLimit = 256
	devTi.Width = 40
	devTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	imgTi := textinput.New()
	imgTi.Placeholder = "16"
	imgTi.CharLimit = 5
	imgTi.Width = 10
	imgTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	prog := progress.New(progress.WithGradient(cBlue, cCyan))
	prog.Width = 46

	return writeModel{
		step:        writeStepIsoPath,
		isoInput:    ti,
		devInput:    devTi,
		imgInput:    imgTi,
		loadSpinner: sp,
		scheme:      "gpt",
		prog:        prog,
		imgSizeGB:   16,
	}
}

func (m writeModel) sidebarStep() int {
	switch m.step {
	case writeStepIsoPath, writeStepLoading:
		return 0
	case writeStepInfo:
		return 1
	case writeStepTarget, writeStepManualDevice, writeStepImageSize, writeStepFormat:
		return 2
	case writeStepScheme:
		return 3
	case writeStepBypass:
		return 4
	case writeStepConfirm:
		return 5
	case writeStepWriting, writeStepDone:
		return 6
	}
	return 0
}

func (m writeModel) helpText() string {
	switch m.step {
	case writeStepIsoPath:
		return "enter confirm  esc back"
	case writeStepLoading:
		return ""
	case writeStepInfo:
		return "enter continue  esc back"
	case writeStepTarget:
		return "↑/↓ navigate  enter select  esc back"
	case writeStepManualDevice:
		return "enter confirm  esc back"
	case writeStepImageSize:
		return "enter confirm  esc back"
	case writeStepFormat:
		return "↑/↓ navigate  enter select  esc back"
	case writeStepScheme:
		return "↑/↓ navigate  enter select  esc back"
	case writeStepBypass:
		return "↑/↓ move  space toggle  enter continue  esc back"
	case writeStepConfirm:
		return "enter/y write  n/esc cancel"
	case writeStepWriting:
		return ""
	case writeStepDone:
		return "enter menu"
	}
	return "esc back"
}

func (m writeModel) Init() tea.Cmd {
	return m.isoInput.Focus()
}

func (m writeModel) Update(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case writeStepIsoPath:
		return m.updateIsoPath(msg)
	case writeStepLoading:
		return m.updateLoading(msg)
	case writeStepInfo:
		return m.updateInfo(msg)
	case writeStepTarget:
		return m.updateTarget(msg)
	case writeStepManualDevice:
		return m.updateManualDevice(msg)
	case writeStepImageSize:
		return m.updateImageSize(msg)
	case writeStepFormat:
		return m.updateFormat(msg)
	case writeStepScheme:
		return m.updateScheme(msg)
	case writeStepBypass:
		return m.updateBypass(msg)
	case writeStepConfirm:
		return m.updateConfirm(msg)
	case writeStepWriting:
		return m.updateWriting(msg)
	case writeStepDone:
		return m.updateDone(msg)
	}
	return m, nil
}

func (m writeModel) updateIsoPath(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		m.isoPath = m.isoInput.Value()
		if m.isoPath == "" {
			return m, nil
		}
		m.step = writeStepLoading
		m.loadErr = ""
		return m, tea.Batch(
			m.loadSpinner.Tick,
			func() tea.Msg {
				info, err := getIsoInfo(m.isoPath)
				return isoInfoMsg{info, err}
			},
		)
	}
	var cmd tea.Cmd
	m.isoInput, cmd = m.isoInput.Update(msg)
	return m, cmd
}

func (m writeModel) updateLoading(msg tea.Msg) (writeModel, tea.Cmd) {
	switch msg := msg.(type) {
	case isoInfoMsg:
		if msg.err != nil {
			m.loadErr = msg.err.Error()
			m.step = writeStepIsoPath
			return m, m.isoInput.Focus()
		}
		m.isoInfo = msg.info
		m.isWin11 = msg.info.IsWindows11()
		m.bypass = m.isWin11
		m.step = writeStepInfo
		return m, func() tea.Msg {
			devs, err := getDevices()
			return devicesMsg{devs, err}
		}
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.loadSpinner, cmd = m.loadSpinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m writeModel) updateInfo(msg tea.Msg) (writeModel, tea.Cmd) {
	switch msg := msg.(type) {
	case devicesMsg:
		if msg.err == nil {
			m.devices = msg.devices
		}
	case tea.KeyMsg:
		if msg.String() == "enter" {
			m.step = writeStepTarget
			m.devCursor = 0
			m.useImage = false
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) updateTarget(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		totalItems := len(m.devices) + 2
		switch keyMsg.String() {
		case "up", "k":
			if m.devCursor > 0 {
				m.devCursor--
			}
		case "down", "j":
			if m.devCursor < totalItems-1 {
				m.devCursor++
			}
		case "enter":
			if m.devCursor == len(m.devices) {
				m.useImage = true
				m.manualDev = false
				m.step = writeStepImageSize
				return m, m.imgInput.Focus()
			}
			if m.devCursor == len(m.devices)+1 {
				m.useImage = false
				m.manualDev = true
				m.force = true
				m.step = writeStepManualDevice
				return m, m.devInput.Focus()
			}
			m.useImage = false
			m.manualDev = false
			m.force = false
			m.step = writeStepScheme
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) updateManualDevice(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		val := m.devInput.Value()
		if val == "" {
			return m, nil
		}
		m.step = writeStepScheme
		return m, nil
	}
	var cmd tea.Cmd
	m.devInput, cmd = m.devInput.Update(msg)
	return m, cmd
}

func (m writeModel) updateImageSize(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		val := m.imgInput.Value()
		if val == "" {
			val = "16"
		}
		size := 16
		if _, err := fmt.Sscanf(val, "%d", &size); err != nil || size < 1 {
			size = 16
		}
		m.imgSizeGB = size
		m.step = writeStepFormat
		m.formatCursor = 0
		return m, nil
	}
	var cmd tea.Cmd
	m.imgInput, cmd = m.imgInput.Update(msg)
	return m, cmd
}

func (m writeModel) updateFormat(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "up", "k":
			if m.formatCursor > 0 {
				m.formatCursor--
			}
		case "down", "j":
			if m.formatCursor < len(AllFormats)-1 {
				m.formatCursor++
			}
		case "enter":
			m.imgFormat = AllFormats[m.formatCursor]
			m.step = writeStepScheme
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) updateScheme(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "up", "k":
			if m.schemeCursor > 0 {
				m.schemeCursor--
			}
		case "down", "j":
			if m.schemeCursor < 1 {
				m.schemeCursor++
			}
		case "enter":
			if m.schemeCursor == 0 {
				m.scheme = "gpt"
			} else {
				m.scheme = "mbr"
			}
			if m.isWin11 {
				m.step = writeStepBypass
			} else {
				m.step = writeStepConfirm
			}
			return m, nil
		}
	}
	return m, nil
}

type bypassField int

const (
	bypassFieldTPM bypassField = iota
	bypassFieldMS2023
)

func (m writeModel) updateBypass(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case " ", "tab":
			switch m.bypassCursor {
			case bypassFieldTPM:
				m.bypass = !m.bypass
			case bypassFieldMS2023:
				m.ms2023 = !m.ms2023
			}
		case "up", "k":
			if m.bypassCursor > 0 {
				m.bypassCursor--
			}
		case "down", "j":
			if m.bypassCursor < 1 {
				m.bypassCursor++
			}
		case "enter":
			m.step = writeStepConfirm
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) updateConfirm(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "enter", "y":
			m.step = writeStepWriting
			m.progressPct = 0

			progressCh := make(chan float64, 100)
			doneCh := make(chan writeResult, 1)
			m.progressCh = progressCh

			target := m.targetPath()
			imgSize := 0
			formatStr := ""
			if m.useImage {
				imgSize = m.imgSizeGB
				formatStr = m.imgFormat.String()
			}

			go runWriteFull(m.isoPath, target, m.scheme, m.bypass, m.ms2023, m.force, imgSize, formatStr, progressCh, doneCh)

			return m, tea.Batch(
				listenProgress(progressCh),
				listenDone(doneCh),
			)
		case "n":
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) updateWriting(msg tea.Msg) (writeModel, tea.Cmd) {
	switch msg := msg.(type) {
	case writeProgressMsg:
		m.progressPct = float64(msg)
		if m.progressPct > 1.0 {
			m.progressPct = 1.0
		}
		return m, listenProgress(m.progressCh)
	case writeDoneMsg:
		m.step = writeStepDone
		m.resultOutput = msg.output
		if msg.err != nil {
			m.resultErr = msg.err.Error()
			if msg.output != "" {
				m.resultErr = msg.output
			}
		}
		return m, nil
	case progress.FrameMsg:
		progressModel, cmd := m.prog.Update(msg)
		m.prog = progressModel.(progress.Model)
		return m, cmd
	}
	return m, nil
}

func (m writeModel) updateDone(msg tea.Msg) (writeModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m writeModel) targetPath() string {
	if m.useImage {
		ext := m.imgFormat.String()
		if ext == "raw" {
			ext = "img"
		}
		return "avvio-output." + ext
	}
	if m.manualDev {
		return m.devInput.Value()
	}
	if m.devCursor < len(m.devices) {
		return m.devices[m.devCursor].Path
	}
	return "avvio-output.img"
}

func (m writeModel) View() string {
	return m.viewContent()
}

func (m writeModel) viewContent() string {
	switch m.step {
	case writeStepIsoPath:
		return m.viewIsoPath()
	case writeStepLoading:
		return m.viewLoading()
	case writeStepInfo:
		return m.viewInfo()
	case writeStepTarget:
		return m.viewTarget()
	case writeStepManualDevice:
		return m.viewManualDevice()
	case writeStepImageSize:
		return m.viewImageSize()
	case writeStepFormat:
		return m.viewFormat()
	case writeStepScheme:
		return m.viewScheme()
	case writeStepBypass:
		return m.viewBypass()
	case writeStepConfirm:
		return m.viewConfirm()
	case writeStepWriting:
		return m.viewWriting()
	case writeStepDone:
		return m.viewDone()
	default:
		return ""
	}
}

func (m writeModel) viewIsoPath() string {
	var b strings.Builder
	if m.loadErr != "" {
		b.WriteString(sNo.Render("Error: "+m.loadErr) + "\n\n")
	}
	b.WriteString(sBody.Render("Enter path to ISO file:") + "\n\n")
	b.WriteString(m.isoInput.View())
	return b.String()
}

func (m writeModel) viewLoading() string {
	return fmt.Sprintf("%s Analyzing ISO...", m.loadSpinner.View())
}

func (m writeModel) viewInfo() string {
	var b strings.Builder
	if m.isoInfo != nil {
		info := m.isoInfo
		sizeMB := float64(info.VolumeSize) / (1024 * 1024)
		b.WriteString(renderKeyVal("Volume ID:", info.VolumeID) + "\n")
		b.WriteString(renderKeyVal("Size:", fmt.Sprintf("%.1f MB", sizeMB)) + "\n")
		b.WriteString(renderKeyVal("Boot type:", info.BootType) + "\n")
		b.WriteString(renderKeyVal("Hybrid:", boolYesNo(info.IsHybrid)) + "\n")
		b.WriteString(renderKeyVal("EFI:", boolYesNo(info.HasEfi)) + "\n")
		b.WriteString(renderKeyVal("Detected OS:", info.OsString()) + "\n")
		if info.Has4GBFile {
			b.WriteString(renderKeyVal("4GB+ file:", "yes (WIM split needed)") + "\n")
		}
	}
	return b.String()
}

func (m writeModel) viewTarget() string {
	var b strings.Builder
	if len(m.devices) == 0 {
		b.WriteString(sSub.Render("No removable devices found.") + "\n\n")
	} else {
		for i, dev := range m.devices {
			label := fmt.Sprintf("%s — %s (%.1f GB)", dev.Path, dev.Label(), dev.SizeGB())
			if dev.ReadOnly {
				label += " [read-only]"
			}
			b.WriteString(renderMenuItem(m.devCursor, i, label) + "\n")
		}
		b.WriteString("\n")
	}
	b.WriteString(renderSeparator(0) + "\n\n")
	b.WriteString(renderMenuItem(m.devCursor, len(m.devices), "Create image file instead") + "\n")
	b.WriteString(renderMenuItem(m.devCursor, len(m.devices)+1, "Enter device path manually (--force)") + "\n")
	return b.String()
}

func (m writeModel) viewManualDevice() string {
	var b strings.Builder
	b.WriteString(sNo.Render("WARNING: --force mode — safety checks bypassed!"))
	b.WriteString("\n\n")
	b.WriteString(sBody.Render("Enter device path:") + "\n\n")
	b.WriteString(m.devInput.View())
	return b.String()
}

func (m writeModel) viewImageSize() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Enter image size in GB:") + "\n\n")
	b.WriteString(m.imgInput.View())
	return b.String()
}

func (m writeModel) viewFormat() string {
	var b strings.Builder
	for i, f := range AllFormats {
		b.WriteString(renderMenuItem(m.formatCursor, i, f.Label()) + "\n")
	}
	return b.String()
}

func (m writeModel) viewScheme() string {
	var b strings.Builder
	schemes := []struct{ label, desc string }{
		{"GPT", "UEFI systems (recommended)"},
		{"MBR", "Legacy BIOS systems"},
	}
	for i, s := range schemes {
		b.WriteString(renderMenuItemDesc(m.schemeCursor, i, s.label, s.desc) + "\n")
	}
	return b.String()
}

func (m writeModel) viewBypass() string {
	var b strings.Builder
	type toggle struct {
		checked bool
		label   string
		desc    string
	}
	toggles := []toggle{
		{m.bypass, "Bypass Windows 11 requirements", "TPM, Secure Boot, RAM, MS account"},
		{m.ms2023, "2023 Secure Boot CA bootloaders", "Replace with UEFI CA 2023 signed versions"},
	}
	for i, t := range toggles {
		check := sSub.Render("[ ]")
		if t.checked {
			check = sOK.Render("[x]")
		}
		style := sBody
		if int(m.bypassCursor) == i {
			style = sKey
		}
		b.WriteString(check + " " + style.Render(t.label) + "\n")
		b.WriteString(pad(4) + sSub.Render(t.desc) + "\n")
	}
	return b.String()
}

func (m writeModel) viewConfirm() string {
	var b strings.Builder
	target := m.targetPath()
	if m.useImage {
		target = fmt.Sprintf("%s (%d GB %s)", target, m.imgSizeGB, m.imgFormat.Label())
	}
	b.WriteString(renderKeyVal("ISO:", m.isoPath) + "\n")
	b.WriteString(renderKeyVal("Target:", target) + "\n")
	b.WriteString(renderKeyVal("Scheme:", strings.ToUpper(m.scheme)) + "\n")
	if m.isWin11 {
		b.WriteString(renderKeyVal("Win11 bypass:", boolYesNo(m.bypass)) + "\n")
		b.WriteString(renderKeyVal("2023 CA boot:", boolYesNo(m.ms2023)) + "\n")
	}
	if !m.useImage {
		b.WriteString("\n")
		b.WriteString(sNo.Render("This will erase all data on the target!"))
		if m.force {
			b.WriteString("\n")
			b.WriteString(sNo.Render("FORCE MODE: Safety checks bypassed!"))
		}
	}
	return b.String()
}

func (m writeModel) viewWriting() string {
	var b strings.Builder
	b.WriteString(m.prog.ViewAs(m.progressPct))
	b.WriteString(fmt.Sprintf("  %s", sSub.Render(fmt.Sprintf("%.0f%%", m.progressPct*100))))
	return b.String()
}

func (m writeModel) viewDone() string {
	var b strings.Builder
	if m.resultErr != "" {
		b.WriteString(sNo.Render("Write failed!"))
		b.WriteString("\n\n")
		b.WriteString(sSub.Render(m.resultErr))
	} else {
		b.WriteString(sOK.Render("Write complete!"))
		if m.resultOutput != "" {
			b.WriteString("\n\n")
			b.WriteString(sSub.Render(strings.TrimSpace(m.resultOutput)))
		}
	}
	return b.String()
}

func listenProgress(ch <-chan float64) tea.Cmd {
	return func() tea.Msg {
		pct, ok := <-ch
		if !ok {
			return nil
		}
		return writeProgressMsg(pct)
	}
}

func listenDone(ch <-chan writeResult) tea.Cmd {
	return func() tea.Msg {
		res := <-ch
		return writeDoneMsg{output: res.output, err: res.err}
	}
}
