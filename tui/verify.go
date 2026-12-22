package main

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/spinner"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

var verifySteps = []stepDef{
	{"ISO Path", "Select the file to verify"},
	{"Result", "Checksum comparison"},
}

type verifyStep int

const (
	verifyStepPath verifyStep = iota
	verifyStepHash
	verifyStepRunning
	verifyStepResult
)

type verifyDoneMsg struct {
	output string
	err    error
}

type verifyModel struct {
	step      verifyStep
	done      bool
	pathInput textinput.Model
	hashInput textinput.Model
	isoPath   string
	hash      string
	spinner   spinner.Model
	result    string
	resultOk  bool
}

func newVerifyModel() verifyModel {
	pathTi := textinput.New()
	pathTi.Placeholder = "/path/to/image.iso"
	pathTi.Focus()
	pathTi.CharLimit = 512
	pathTi.Width = 46
	pathTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	hashTi := textinput.New()
	hashTi.Placeholder = "sha256 hex digest (64 chars)"
	hashTi.CharLimit = 64
	hashTi.Width = 46
	hashTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	return verifyModel{
		step:      verifyStepPath,
		pathInput: pathTi,
		hashInput: hashTi,
		spinner:   sp,
	}
}

func (m verifyModel) sidebarStep() int {
	switch m.step {
	case verifyStepPath:
		return 0
	case verifyStepHash, verifyStepRunning, verifyStepResult:
		return 1
	}
	return 0
}

func (m verifyModel) helpText() string {
	switch m.step {
	case verifyStepPath:
		return "enter confirm  esc back"
	case verifyStepHash:
		return "enter verify  esc back"
	case verifyStepRunning:
		return ""
	case verifyStepResult:
		return "enter menu"
	}
	return "esc back"
}

func (m verifyModel) Init() tea.Cmd {
	return m.pathInput.Focus()
}

func (m verifyModel) Update(msg tea.Msg) (verifyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case verifyStepPath:
		return m.updatePath(msg)
	case verifyStepHash:
		return m.updateHash(msg)
	case verifyStepRunning:
		return m.updateRunning(msg)
	case verifyStepResult:
		return m.updateResult(msg)
	}
	return m, nil
}

func (m verifyModel) updatePath(msg tea.Msg) (verifyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		m.isoPath = m.pathInput.Value()
		if m.isoPath == "" {
			return m, nil
		}
		m.step = verifyStepHash
		return m, m.hashInput.Focus()
	}
	var cmd tea.Cmd
	m.pathInput, cmd = m.pathInput.Update(msg)
	return m, cmd
}

func (m verifyModel) updateHash(msg tea.Msg) (verifyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		m.hash = m.hashInput.Value()
		if m.hash == "" {
			return m, nil
		}
		m.step = verifyStepRunning

		doneCh := make(chan writeResult, 1)
		go runVerify(m.isoPath, m.hash, doneCh)

		return m, tea.Batch(
			m.spinner.Tick,
			func() tea.Msg {
				res := <-doneCh
				return verifyDoneMsg{output: res.output, err: res.err}
			},
		)
	}
	var cmd tea.Cmd
	m.hashInput, cmd = m.hashInput.Update(msg)
	return m, cmd
}

func (m verifyModel) updateRunning(msg tea.Msg) (verifyModel, tea.Cmd) {
	switch msg := msg.(type) {
	case verifyDoneMsg:
		m.step = verifyStepResult
		m.result = strings.TrimSpace(msg.output)
		m.resultOk = msg.err == nil
		return m, nil
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.spinner, cmd = m.spinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m verifyModel) updateResult(msg tea.Msg) (verifyModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m verifyModel) View() string {
	return m.viewContent()
}

func (m verifyModel) viewContent() string {
	switch m.step {
	case verifyStepPath:
		return m.viewPath()
	case verifyStepHash:
		return m.viewHash()
	case verifyStepRunning:
		return m.viewRunning()
	case verifyStepResult:
		return m.viewResult()
	default:
		return ""
	}
}

func (m verifyModel) viewPath() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Enter path to ISO file:") + "\n\n")
	b.WriteString(m.pathInput.View())
	return b.String()
}

func (m verifyModel) viewHash() string {
	var b strings.Builder
	b.WriteString(renderKeyVal("ISO:", m.isoPath))
	b.WriteString("\n\n")
	b.WriteString(sBody.Render("Enter expected SHA-256 hash:") + "\n\n")
	b.WriteString(m.hashInput.View())
	return b.String()
}

func (m verifyModel) viewRunning() string {
	return fmt.Sprintf("%s Computing SHA-256...", m.spinner.View())
}

func (m verifyModel) viewResult() string {
	var b strings.Builder
	if m.resultOk {
		b.WriteString(sOK.Render("Checksum verified!"))
		b.WriteString("\n\n")
		b.WriteString(sSub.Render(m.result))
	} else {
		b.WriteString(sNo.Render("Checksum mismatch!"))
		b.WriteString("\n\n")
		b.WriteString(sSub.Render(m.result))
	}
	return b.String()
}
