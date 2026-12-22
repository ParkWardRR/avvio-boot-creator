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

var downloadSteps = []stepDef{
	{"Edition", "Windows version"},
	{"Arch", "CPU architecture"},
	{"Language", "Display language"},
	{"Output", "Save location"},
	{"Download", "Fetch the ISO"},
}

type downloadStep int

const (
	dlStepEdition downloadStep = iota
	dlStepArch
	dlStepFetchLangs
	dlStepLang
	dlStepOutput
	dlStepConfirm
	dlStepDownloading
	dlStepDone
)

type editionsMsg struct {
	editions []string
	err      error
}

type languagesMsg struct {
	langs []string
	err   error
}

type downloadDoneMsg struct {
	output string
	err    error
}

type downloadModel struct {
	step downloadStep
	done bool

	editions      []string
	editionCursor int
	edition       string

	archs      []string
	archCursor int
	arch       string

	loadSpinner spinner.Model
	loadErr     string

	langs      []string
	langCursor int
	lang       string

	outputInput textinput.Model
	outputDir   string

	prog        progress.Model
	progressPct float64
	progressCh  <-chan float64

	resultOutput string
	resultErr    string
}

func newDownloadModel() downloadModel {
	sp := spinner.New()
	sp.Spinner = spinner.MiniDot
	sp.Style = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	outTi := textinput.New()
	outTi.Placeholder = "."
	outTi.CharLimit = 512
	outTi.Width = 46
	outTi.PromptStyle = lipgloss.NewStyle().Foreground(lipgloss.Color(cBlue))

	prog := progress.New(progress.WithGradient(cBlue, cCyan))
	prog.Width = 46

	return downloadModel{
		step:      dlStepEdition,
		editions:  []string{"win11", "win10"},
		archs:     []string{"x64", "arm64"},
		arch:      "x64",
		edition:   "win11",
		outputDir: ".",

		loadSpinner: sp,
		outputInput: outTi,
		prog:        prog,
	}
}

func (m downloadModel) sidebarStep() int {
	switch m.step {
	case dlStepEdition:
		return 0
	case dlStepArch, dlStepFetchLangs:
		return 1
	case dlStepLang:
		return 2
	case dlStepOutput:
		return 3
	case dlStepConfirm, dlStepDownloading, dlStepDone:
		return 4
	}
	return 0
}

func (m downloadModel) helpText() string {
	switch m.step {
	case dlStepEdition:
		return "↑/↓ navigate  enter select  esc back"
	case dlStepArch:
		return "↑/↓ navigate  enter select  esc back"
	case dlStepFetchLangs:
		return ""
	case dlStepLang:
		return "↑/↓ navigate  enter select  esc back"
	case dlStepOutput:
		return "enter confirm  esc back"
	case dlStepConfirm:
		return "enter/y download  n/esc cancel"
	case dlStepDownloading:
		return ""
	case dlStepDone:
		return "enter menu"
	}
	return "esc back"
}

func (m downloadModel) Init() tea.Cmd { return nil }

func (m downloadModel) Update(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "esc" {
			m.done = true
			return m, nil
		}
	}

	switch m.step {
	case dlStepEdition:
		return m.updateEdition(msg)
	case dlStepArch:
		return m.updateArch(msg)
	case dlStepFetchLangs:
		return m.updateFetchLangs(msg)
	case dlStepLang:
		return m.updateLang(msg)
	case dlStepOutput:
		return m.updateOutput(msg)
	case dlStepConfirm:
		return m.updateConfirm(msg)
	case dlStepDownloading:
		return m.updateDownloading(msg)
	case dlStepDone:
		return m.updateDone(msg)
	}
	return m, nil
}

func (m downloadModel) updateEdition(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "up", "k":
			if m.editionCursor > 0 {
				m.editionCursor--
			}
		case "down", "j":
			if m.editionCursor < len(m.editions)-1 {
				m.editionCursor++
			}
		case "enter":
			m.edition = m.editions[m.editionCursor]
			m.step = dlStepArch
			return m, nil
		}
	}
	return m, nil
}

func (m downloadModel) updateArch(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "up", "k":
			if m.archCursor > 0 {
				m.archCursor--
			}
		case "down", "j":
			if m.archCursor < len(m.archs)-1 {
				m.archCursor++
			}
		case "enter":
			m.arch = m.archs[m.archCursor]
			m.step = dlStepFetchLangs
			m.loadErr = ""
			return m, tea.Batch(
				m.loadSpinner.Tick,
				func() tea.Msg {
					langs, err := getLanguages(m.edition, m.arch)
					return languagesMsg{langs, err}
				},
			)
		}
	}
	return m, nil
}

func (m downloadModel) updateFetchLangs(msg tea.Msg) (downloadModel, tea.Cmd) {
	switch msg := msg.(type) {
	case languagesMsg:
		if msg.err != nil {
			m.loadErr = msg.err.Error()
			m.step = dlStepArch
			return m, nil
		}
		m.langs = msg.langs
		if len(m.langs) == 0 {
			m.loadErr = "No languages available"
			m.step = dlStepArch
			return m, nil
		}
		m.step = dlStepLang
		m.langCursor = 0
		for i, l := range m.langs {
			if strings.EqualFold(l, "English") {
				m.langCursor = i
				break
			}
		}
		return m, nil
	case spinner.TickMsg:
		var cmd tea.Cmd
		m.loadSpinner, cmd = m.loadSpinner.Update(msg)
		return m, cmd
	}
	return m, nil
}

func (m downloadModel) updateLang(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "up", "k":
			if m.langCursor > 0 {
				m.langCursor--
			}
		case "down", "j":
			if m.langCursor < len(m.langs)-1 {
				m.langCursor++
			}
		case "enter":
			m.lang = m.langs[m.langCursor]
			m.step = dlStepOutput
			return m, m.outputInput.Focus()
		}
	}
	return m, nil
}

func (m downloadModel) updateOutput(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok && keyMsg.String() == "enter" {
		val := m.outputInput.Value()
		if val == "" {
			val = "."
		}
		m.outputDir = val
		m.step = dlStepConfirm
		return m, nil
	}
	var cmd tea.Cmd
	m.outputInput, cmd = m.outputInput.Update(msg)
	return m, cmd
}

func (m downloadModel) updateConfirm(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		switch keyMsg.String() {
		case "enter", "y":
			m.step = dlStepDownloading
			m.progressPct = 0

			progressCh := make(chan float64, 100)
			doneCh := make(chan writeResult, 1)
			m.progressCh = progressCh

			go runDownload(m.edition, m.lang, m.arch, m.outputDir, progressCh, doneCh)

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

func (m downloadModel) updateDownloading(msg tea.Msg) (downloadModel, tea.Cmd) {
	switch msg := msg.(type) {
	case writeProgressMsg:
		m.progressPct = float64(msg)
		if m.progressPct > 1.0 {
			m.progressPct = 1.0
		}
		return m, listenProgress(m.progressCh)
	case downloadDoneMsg:
		m.step = dlStepDone
		m.resultOutput = msg.output
		if msg.err != nil {
			m.resultErr = msg.err.Error()
			if msg.output != "" {
				m.resultErr = msg.output
			}
		}
		return m, nil
	case writeDoneMsg:
		m.step = dlStepDone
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

func (m downloadModel) updateDone(msg tea.Msg) (downloadModel, tea.Cmd) {
	if keyMsg, ok := msg.(tea.KeyMsg); ok {
		if keyMsg.String() == "enter" || keyMsg.String() == "q" {
			m.done = true
			return m, nil
		}
	}
	return m, nil
}

func (m downloadModel) View() string {
	return m.viewContent()
}

func (m downloadModel) viewContent() string {
	switch m.step {
	case dlStepEdition:
		return m.viewEdition()
	case dlStepArch:
		return m.viewArch()
	case dlStepFetchLangs:
		return m.viewFetchLangs()
	case dlStepLang:
		return m.viewLang()
	case dlStepOutput:
		return m.viewOutput()
	case dlStepConfirm:
		return m.viewConfirm()
	case dlStepDownloading:
		return m.viewDownloading()
	case dlStepDone:
		return m.viewDone()
	default:
		return ""
	}
}

func (m downloadModel) viewEdition() string {
	var b strings.Builder
	for i, ed := range m.editions {
		b.WriteString(renderMenuItem(m.editionCursor, i, ed) + "\n")
	}
	return b.String()
}

func (m downloadModel) viewArch() string {
	var b strings.Builder
	if m.loadErr != "" {
		b.WriteString(sNo.Render("Error: "+m.loadErr) + "\n\n")
	}
	descs := map[string]string{
		"x64":   "Intel/AMD 64-bit",
		"arm64": "ARM 64-bit (Snapdragon, Apple Silicon VM)",
	}
	for i, a := range m.archs {
		b.WriteString(renderMenuItemDesc(m.archCursor, i, a, descs[a]) + "\n")
	}
	return b.String()
}

func (m downloadModel) viewFetchLangs() string {
	return fmt.Sprintf("%s Fetching available languages...", m.loadSpinner.View())
}

func (m downloadModel) viewLang() string {
	var b strings.Builder
	visibleStart := 0
	visibleEnd := len(m.langs)
	maxVisible := 15
	if len(m.langs) > maxVisible {
		visibleStart = m.langCursor - maxVisible/2
		if visibleStart < 0 {
			visibleStart = 0
		}
		visibleEnd = visibleStart + maxVisible
		if visibleEnd > len(m.langs) {
			visibleEnd = len(m.langs)
			visibleStart = visibleEnd - maxVisible
		}
	}

	if visibleStart > 0 {
		b.WriteString(sSub.Render(fmt.Sprintf("  ^ %d more", visibleStart)) + "\n")
	}
	for i := visibleStart; i < visibleEnd; i++ {
		b.WriteString(renderMenuItem(m.langCursor, i, m.langs[i]) + "\n")
	}
	if visibleEnd < len(m.langs) {
		b.WriteString(sSub.Render(fmt.Sprintf("  v %d more", len(m.langs)-visibleEnd)) + "\n")
	}
	return b.String()
}

func (m downloadModel) viewOutput() string {
	var b strings.Builder
	b.WriteString(sBody.Render("Enter output directory:") + "\n\n")
	b.WriteString(m.outputInput.View())
	return b.String()
}

func (m downloadModel) viewConfirm() string {
	var b strings.Builder
	b.WriteString(renderKeyVal("Edition:", m.edition) + "\n")
	b.WriteString(renderKeyVal("Architecture:", m.arch) + "\n")
	b.WriteString(renderKeyVal("Language:", m.lang) + "\n")
	b.WriteString(renderKeyVal("Output:", m.outputDir) + "\n")
	return b.String()
}

func (m downloadModel) viewDownloading() string {
	var b strings.Builder
	b.WriteString(m.prog.ViewAs(m.progressPct))
	b.WriteString(fmt.Sprintf("  %s", sSub.Render(fmt.Sprintf("%.0f%%", m.progressPct*100))))
	return b.String()
}

func (m downloadModel) viewDone() string {
	var b strings.Builder
	if m.resultErr != "" {
		b.WriteString(sNo.Render("Download failed!"))
		b.WriteString("\n\n")
		b.WriteString(sSub.Render(m.resultErr))
	} else {
		b.WriteString(sOK.Render("Download complete!"))
		if m.resultOutput != "" {
			b.WriteString("\n\n")
			b.WriteString(sSub.Render(strings.TrimSpace(m.resultOutput)))
		}
	}
	return b.String()
}
