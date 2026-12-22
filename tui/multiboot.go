package main

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/spinner"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

var multibootSteps = []stepDef{
	{"ISO Dir", "Path to ISO files"},
	{"Scheme", "Partition table type"},
	{"Plan", "Review the layout"},
}

type multibootStep int

const (
	mbStepIsoDir multibootStep = iota
	mbStepScheme
	mbStepLoading
	mbStepPlan
	mbStepDone
)

type multibootPlanMsg struct {
	plan *MultiBootPlan
	err  error
}

type multibootModel struct {
	step multibootStep
	done bool

	dirInput     textinput.Model
	isoDir       string
	schemeCursor int
	scheme       string
	loadSpinner  spinner.Model
	loadErr      string
	plan         *MultiBootPlan
}

func newMultibootModel() multibootModel {
	ti := textinput.New()
	ti.Placeholder = "/path/to/iso/directory"
	ti.Focus()
	ti.CharLimit = 512
	ti.Width = 46
	ti.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	return multibootModel{
		step:        mbStepIsoDir,
		dirInput:    ti,
		scheme:      "gpt",
		loadSpinner: sp,
	}
}

func (m multibootModel) sidebarStep() int {
	switch m.step {
	case mbStepIsoDir:
		return 0
	case mbStepScheme, mbStepLoading:
		return 1
	case mbStepPlan, mbStepDone:
		return 2
	}
	return 0
}

func (m multibootModel) helpText() string {
	switch m.step {
	case mbStepIsoDir:
		return "enter confirm  esc back"
	case mbStepScheme:
		return "↑/↓ navigate  enter select  esc back"
	case mbStepLoading:
		return ""
	case mbStepPlan, mbStepDone:
		return "enter menu"
	}
	return "esc back"
}

func (m multibootModel) Init() tea.Cmd {
	return m.dirInput.Focus()
}

func (m multibootModel) Update(msg tea.Msg) (multibootModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case mbStepIsoDir:
		return m.updateIsoDir(msg)
	case mbStepScheme:
		return m.updateScheme(msg)
	case mbStepLoading:
		return m.updateLoading(msg)
	case mbStepPlan:
		return m.updatePlan(msg)
	case mbStepDone:
		return m.updateDone(msg)
	}
	return m, nil
}

func (m multibootModel) updateIsoDir(msg tea.Msg) (multibootModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		m.isoDir = m.dirInput.Value()
		if m.isoDir == "" {
			return m, nil
		}
		m.step = mbStepScheme
		return m, nil
	}
	var cmd tea.Cmd
	m.dirInput, cmd = m.dirInput.Update(msg)
	return m, cmd
}

func (m multibootModel) updateScheme(msg tea.Msg) (multibootModel, tea.Cmd) {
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
			m.step = mbStepLoading
			m.loadErr = ""
			return m, tea.Batch(
				m.loadSpinner.Tick,
				func() tea.Msg {
					plan, err := getMultibootPlan(m.isoDir, m.scheme)
					return multibootPlanMsg{plan, err}
				},
			)
		}
	}
	return m, nil
}

func (m multibootModel) updateLoading(msg tea.Msg) (multibootModel, tea.Cmd) {
	switch msg := msg.(type) {
	case multibootPlanMsg:
		if msg.err != nil {
			m.loadErr = msg.err.Error()
			m.step = mbStepIsoDir
			return m, m.dirInput.Focus()
		}
		m.plan = msg.plan
		m.step = mbStepPlan
		return m, nil
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.loadSpinner, cmd = m.loadSpinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m multibootModel) updatePlan(msg tea.Msg) (multibootModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m multibootModel) updateDone(msg tea.Msg) (multibootModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m multibootModel) View() string {
	return m.viewContent()
}

func (m multibootModel) viewContent() string {
	switch m.step {
	case mbStepIsoDir:
		return m.viewIsoDir()
	case mbStepScheme:
		return m.viewScheme()
	case mbStepLoading:
		return m.viewLoading()
	case mbStepPlan:
		return m.viewPlan()
	default:
		return ""
	}
}

func (m multibootModel) viewIsoDir() string {
	var b strings.Builder
	if m.loadErr != "" {
		b.WriteString(sNo.Render("Error: "+m.loadErr) + "\n\n")
	}
	b.WriteString(sBody.Render("Enter path to directory containing ISO files:") + "\n\n")
	b.WriteString(m.dirInput.View())
	return b.String()
}

func (m multibootModel) viewScheme() string {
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

func (m multibootModel) viewLoading() string {
	return fmt.Sprintf("%s Scanning ISOs and generating plan...", m.loadSpinner.View())
}

func (m multibootModel) viewPlan() string {
	var b strings.Builder

	if m.plan == nil {
		b.WriteString(sSub.Render("No plan available."))
		return b.String()
	}

	b.WriteString(sAccent.Render("Partition Layout"))
	b.WriteString("  " + sSub.Render(strings.ToUpper(m.plan.PartitionPlan.Scheme)))
	b.WriteString("\n" + renderSeparator(0) + "\n\n")

	for i, p := range m.plan.PartitionPlan.Partitions {
		boot := ""
		if p.Bootable {
			boot = " (boot)"
		}
		b.WriteString(fmt.Sprintf("  %s #%d  %s — %s%s\n",
			sKey.Render(fmt.Sprintf("%-12s", p.Label)),
			i,
			p.Filesystem,
			sSub.Render(p.PartitionType),
			boot))
	}

	b.WriteString("\n")
	b.WriteString(sAccent.Render("ISO Entries"))
	b.WriteString("\n" + renderSeparator(0) + "\n\n")

	for _, iso := range m.plan.Isos {
		sizeGB := float64(iso.Size) / (1024 * 1024 * 1024)
		b.WriteString(fmt.Sprintf("  %s  %s\n",
			sKey.Render(iso.Label),
			sSub.Render(fmt.Sprintf("%.1f GB — %s", sizeGB, iso.Filename))))
	}

	b.WriteString("\n" + renderSeparator(0) + "\n\n")
	b.WriteString(sSub.Render("Next steps (CLI):"))
	b.WriteString("\n")
	b.WriteString(sSub.Render("  avvio multiboot config --iso-dir <dir>"))
	b.WriteString("\n")
	b.WriteString(sSub.Render("  avvio multiboot setup --boot-dir <dir> --iso-dir <dir>"))

	return b.String()
}
