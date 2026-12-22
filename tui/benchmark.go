package main

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/spinner"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

var benchSteps = []stepDef{
	{"Configure", "Set data size"},
	{"Result", "Benchmark output"},
}

type benchmarkStep int

const (
	benchStepSize benchmarkStep = iota
	benchStepRunning
	benchStepResult
)

type benchmarkDoneMsg struct {
	output string
	err    error
}

type benchmarkModel struct {
	step      benchmarkStep
	done      bool
	sizeInput textinput.Model
	sizeMB    int
	spinner   spinner.Model
	result    string
	resultErr string
}

func newBenchmarkModel() benchmarkModel {
	ti := textinput.New()
	ti.Placeholder = "100"
	ti.CharLimit = 6
	ti.Width = 10
	ti.Focus()
	ti.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	return benchmarkModel{
		step:      benchStepSize,
		sizeInput: ti,
		sizeMB:    100,
		spinner:   sp,
	}
}

func (m benchmarkModel) sidebarStep() int {
	switch m.step {
	case benchStepSize:
		return 0
	case benchStepRunning, benchStepResult:
		return 1
	}
	return 0
}

func (m benchmarkModel) helpText() string {
	switch m.step {
	case benchStepSize:
		return "enter run  esc back"
	case benchStepRunning:
		return ""
	case benchStepResult:
		return "enter menu"
	}
	return "esc back"
}

func (m benchmarkModel) Init() tea.Cmd {
	return m.sizeInput.Focus()
}

func (m benchmarkModel) Update(msg tea.Msg) (benchmarkModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case benchStepSize:
		return m.updateSize(msg)
	case benchStepRunning:
		return m.updateRunning(msg)
	case benchStepResult:
		return m.updateResult(msg)
	}
	return m, nil
}

func (m benchmarkModel) updateSize(msg tea.Msg) (benchmarkModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		val := m.sizeInput.Value()
		if val == "" {
			val = "100"
		}
		size := 100
		if _, err := fmt.Sscanf(val, "%d", &size); err != nil || size < 1 {
			size = 100
		}
		m.sizeMB = size
		m.step = benchStepRunning

		doneCh := make(chan writeResult, 1)
		go runBenchmark(m.sizeMB, doneCh)

		return m, tea.Batch(
			m.spinner.Tick,
			func() tea.Msg {
				res := <-doneCh
				return benchmarkDoneMsg{output: res.output, err: res.err}
			},
		)
	}
	var cmd tea.Cmd
	m.sizeInput, cmd = m.sizeInput.Update(msg)
	return m, cmd
}

func (m benchmarkModel) updateRunning(msg tea.Msg) (benchmarkModel, tea.Cmd) {
	switch msg := msg.(type) {
	case benchmarkDoneMsg:
		m.step = benchStepResult
		m.result = strings.TrimSpace(msg.output)
		if msg.err != nil {
			m.resultErr = msg.err.Error()
			if msg.output != "" {
				m.resultErr = strings.TrimSpace(msg.output)
			}
		}
		return m, nil
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.spinner, cmd = m.spinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m benchmarkModel) updateResult(msg tea.Msg) (benchmarkModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m benchmarkModel) View() string {
	return m.viewContent()
}

func (m benchmarkModel) viewContent() string {
	switch m.step {
	case benchStepSize:
		return m.viewSize()
	case benchStepRunning:
		return m.viewRunning()
	case benchStepResult:
		return m.viewResult()
	default:
		return ""
	}
}

func (m benchmarkModel) viewSize() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Enter data size in MB:") + "\n\n")
	b.WriteString(m.sizeInput.View())
	return b.String()
}

func (m benchmarkModel) viewRunning() string {
	return fmt.Sprintf("%s Running %d MB benchmark (scalar vs SIMD)...", m.spinner.View(), m.sizeMB)
}

func (m benchmarkModel) viewResult() string {
	var b strings.Builder
	if m.resultErr != "" {
		b.WriteString(sNo.Render("Benchmark failed!"))
		b.WriteString("\n\n")
		b.WriteString(sSub.Render(m.resultErr))
	} else {
		b.WriteString(sOK.Render("Benchmark complete!"))
		b.WriteString("\n\n")
		b.WriteString(sBody.Render(m.result))
	}
	return b.String()
}
