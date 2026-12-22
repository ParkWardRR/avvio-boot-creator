package main

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/spinner"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

var safetySteps = []stepDef{
	{"Device", "Select target drive"},
	{"Result", "Safety assessment"},
}

type safetyStep int

const (
	safetyStepDevice safetyStep = iota
	safetyStepIso
	safetyStepLoading
	safetyStepResult
)

type safetyMsg struct {
	risk *DriveRisk
	err  error
}

type safetyDevicesMsg struct {
	devices []BlockDevice
	err     error
}

type safetyModel struct {
	step safetyStep
	done bool

	devices   []BlockDevice
	devCursor int

	isoInput textinput.Model
	isoPath  string

	loadSpinner spinner.Model
	loadErr     string

	risk *DriveRisk
}

func newSafetyModel() safetyModel {
	isoTi := textinput.New()
	isoTi.Placeholder = "(optional) /path/to/image.iso"
	isoTi.CharLimit = 512
	isoTi.Width = 46
	isoTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	return safetyModel{
		step:        safetyStepDevice,
		isoInput:    isoTi,
		loadSpinner: sp,
	}
}

func (m safetyModel) sidebarStep() int {
	switch m.step {
	case safetyStepDevice:
		return 0
	case safetyStepIso, safetyStepLoading, safetyStepResult:
		return 1
	}
	return 0
}

func (m safetyModel) helpText() string {
	switch m.step {
	case safetyStepDevice:
		return "↑/↓ navigate  enter select  esc back"
	case safetyStepIso:
		return "enter check  esc back"
	case safetyStepLoading:
		return ""
	case safetyStepResult:
		return "enter menu"
	}
	return "esc back"
}

func (m safetyModel) Init() tea.Cmd {
	return func() tea.Msg {
		devs, err := getDevices()
		return safetyDevicesMsg{devs, err}
	}
}

func (m safetyModel) Update(msg tea.Msg) (safetyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case safetyStepDevice:
		return m.updateDevice(msg)
	case safetyStepIso:
		return m.updateIso(msg)
	case safetyStepLoading:
		return m.updateLoading(msg)
	case safetyStepResult:
		return m.updateResult(msg)
	}
	return m, nil
}

func (m safetyModel) updateDevice(msg tea.Msg) (safetyModel, tea.Cmd) {
	switch msg := msg.(type) {
	case safetyDevicesMsg:
		if msg.err == nil {
			m.devices = msg.devices
		}
		return m, nil
	case tea.KeyMsg:
		switch msg.String() {
		case "up", "k":
			if m.devCursor > 0 {
				m.devCursor--
			}
		case "down", "j":
			if m.devCursor < len(m.devices)-1 {
				m.devCursor++
			}
		case "enter":
			if len(m.devices) == 0 {
				return m, nil
			}
			m.step = safetyStepIso
			return m, m.isoInput.Focus()
		}
	}
	return m, nil
}

func (m safetyModel) updateIso(msg tea.Msg) (safetyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		m.isoPath = m.isoInput.Value()
		m.step = safetyStepLoading
		m.loadErr = ""

		devicePath := m.devices[m.devCursor].Path
		isoPath := m.isoPath

		return m, tea.Batch(
			m.loadSpinner.Tick,
			func() tea.Msg {
				risk, err := getSafety(devicePath, isoPath)
				return safetyMsg{risk, err}
			},
		)
	}
	var cmd tea.Cmd
	m.isoInput, cmd = m.isoInput.Update(msg)
	return m, cmd
}

func (m safetyModel) updateLoading(msg tea.Msg) (safetyModel, tea.Cmd) {
	switch msg := msg.(type) {
	case safetyMsg:
		if msg.err != nil {
			m.loadErr = msg.err.Error()
			m.step = safetyStepDevice
			return m, nil
		}
		m.risk = msg.risk
		m.step = safetyStepResult
		return m, nil
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.loadSpinner, cmd = m.loadSpinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m safetyModel) updateResult(msg tea.Msg) (safetyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m safetyModel) View() string {
	return m.viewContent()
}

func (m safetyModel) viewContent() string {
	switch m.step {
	case safetyStepDevice:
		return m.viewDevice()
	case safetyStepIso:
		return m.viewIso()
	case safetyStepLoading:
		return m.viewLoading()
	case safetyStepResult:
		return m.viewResult()
	default:
		return ""
	}
}

func (m safetyModel) viewDevice() string {
	var b strings.Builder
	if m.loadErr != "" {
		b.WriteString(sNo.Render("Error: "+m.loadErr) + "\n\n")
	}
	if len(m.devices) == 0 {
		b.WriteString(sSub.Render("No devices found. Waiting..."))
		return b.String()
	}
	for i, dev := range m.devices {
		label := fmt.Sprintf("%s — %s (%.1f GB)", dev.Path, dev.Label(), dev.SizeGB())
		if dev.ReadOnly {
			label += " [read-only]"
		}
		b.WriteString(renderMenuItem(m.devCursor, i, label) + "\n")
	}
	return b.String()
}

func (m safetyModel) viewIso() string {
	var b strings.Builder
	dev := m.devices[m.devCursor]
	b.WriteString(renderKeyVal("Device:", fmt.Sprintf("%s — %s (%.1f GB)", dev.Path, dev.Label(), dev.SizeGB())))
	b.WriteString("\n\n")
	b.WriteString(sBody.Render("Enter ISO path for size comparison (or press enter to skip):") + "\n\n")
	b.WriteString(m.isoInput.View())
	return b.String()
}

func (m safetyModel) viewLoading() string {
	return fmt.Sprintf("%s Assessing drive safety...", m.loadSpinner.View())
}

func (m safetyModel) viewResult() string {
	var b strings.Builder

	if m.risk == nil {
		b.WriteString(sSub.Render("No result."))
		return b.String()
	}

	dev := m.devices[m.devCursor]
	b.WriteString(renderKeyVal("Device:", fmt.Sprintf("%s — %s (%.1f GB)", dev.Path, dev.Label(), dev.SizeGB())))
	b.WriteString("\n\n")

	switch m.risk.Level {
	case "Safe":
		b.WriteString(sOK.Render("  SAFE"))
		b.WriteString("  " + sSub.Render("No issues detected"))
	case "Caution":
		b.WriteString(sWarn.Render("  CAUTION"))
	case "Dangerous":
		b.WriteString(sNo.Render("  DANGEROUS"))
	default:
		b.WriteString(sKey.Render("  " + m.risk.Level))
	}
	b.WriteString("\n")

	if len(m.risk.Warnings) > 0 {
		b.WriteString("\n")
		for _, w := range m.risk.Warnings {
			icon := sWarn.Render("!")
			style := sSub
			if m.risk.Level == "Dangerous" {
				icon = sNo.Render("x")
				style = sNo
			}
			b.WriteString(fmt.Sprintf("  %s %s\n", icon, style.Render(w)))
		}
	}

	if m.risk.Blocked {
		b.WriteString("\n")
		b.WriteString(sNo.Render("  Operation blocked — use --force to override"))
	}

	return b.String()
}
