package main

import (
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/harmonica"
)

const fps = 30

type frameMsg time.Time

func tick() tea.Cmd {
	return tea.Tick(time.Second/fps, func(t time.Time) tea.Msg { return frameMsg(t) })
}

type screen int

const (
	screenWrite screen = iota
	screenDownload
	screenMultiboot
	screenVerify
	screenSafety
	screenBenchmark
)

type model struct {
	screen    screen
	dashboard dashboardModel
	download  downloadModel
	multiboot multibootModel
	verify    verifyModel
	safety    safetyModel
	benchmark benchmarkModel
	width     int
	height    int
	quitting  bool

	frame    int
	spring   harmonica.Spring
	caretPos float64
	caretVel float64
	progPos  float64
	progVel  float64
}

func initialModel() model {
	return model{
		screen:    screenWrite,
		dashboard: newDashboardModel(),
		download:  newDownloadModel(),
		multiboot: newMultibootModel(),
		verify:    newVerifyModel(),
		safety:    newSafetyModel(),
		benchmark: newBenchmarkModel(),
		spring:    harmonica.NewSpring(harmonica.FPS(fps), 7.0, 0.65),
	}
}

func (m model) Init() tea.Cmd {
	return tea.Batch(m.dashboard.Init(), tick())
}

func (m model) tabFromKey(key string) (screen, bool) {
	switch key {
	case "1":
		return screenWrite, true
	case "2":
		return screenDownload, true
	case "3":
		return screenMultiboot, true
	case "4":
		return screenVerify, true
	case "5":
		return screenSafety, true
	case "6":
		return screenBenchmark, true
	}
	return 0, false
}

func (m *model) switchTab(s screen) tea.Cmd {
	m.screen = s
	m.caretPos = 0
	m.caretVel = 0
	m.progPos = 0
	m.progVel = 0
	switch s {
	case screenWrite:
		return nil
	case screenDownload:
		m.download = newDownloadModel()
		return m.download.Init()
	case screenMultiboot:
		m.multiboot = newMultibootModel()
		return m.multiboot.Init()
	case screenVerify:
		m.verify = newVerifyModel()
		return m.verify.Init()
	case screenSafety:
		m.safety = newSafetyModel()
		return m.safety.Init()
	case screenBenchmark:
		m.benchmark = newBenchmarkModel()
		return m.benchmark.Init()
	}
	return nil
}

func (m model) Update(msg tea.Msg) (tea.Model, tea.Cmd) {
	switch msg := msg.(type) {
	case tea.WindowSizeMsg:
		m.width = msg.Width
		m.height = msg.Height
	case frameMsg:
		m.frame++
		m.caretPos, m.caretVel = m.spring.Update(m.caretPos, m.caretVel, m.sidebarTarget())
		m.progPos, m.progVel = m.spring.Update(m.progPos, m.progVel, m.progTarget())
		return m, tick()
	case tea.KeyMsg:
		if msg.String() == "ctrl+c" {
			m.quitting = true
			return m, tea.Quit
		}
		if !m.isInputActive() {
			if s, ok := m.tabFromKey(msg.String()); ok && s != m.screen {
				cmd := m.switchTab(s)
				return m, cmd
			}
		}
	}

	var cmd tea.Cmd
	switch m.screen {
	case screenWrite:
		m.dashboard, cmd = m.dashboard.Update(msg)
		if m.dashboard.done {
			m.quitting = true
			return m, tea.Quit
		}
	case screenDownload:
		m.download, cmd = m.download.Update(msg)
		if m.download.done {
			cmd = m.switchTab(screenWrite)
		}
	case screenMultiboot:
		m.multiboot, cmd = m.multiboot.Update(msg)
		if m.multiboot.done {
			cmd = m.switchTab(screenWrite)
		}
	case screenVerify:
		m.verify, cmd = m.verify.Update(msg)
		if m.verify.done {
			cmd = m.switchTab(screenWrite)
		}
	case screenSafety:
		m.safety, cmd = m.safety.Update(msg)
		if m.safety.done {
			cmd = m.switchTab(screenWrite)
		}
	case screenBenchmark:
		m.benchmark, cmd = m.benchmark.Update(msg)
		if m.benchmark.done {
			cmd = m.switchTab(screenWrite)
		}
	}

	return m, cmd
}

func (m model) isInputActive() bool {
	switch m.screen {
	case screenWrite:
		return m.dashboard.isInputActive()
	case screenDownload:
		switch m.download.step {
		case dlStepOutput, dlStepFetchLangs, dlStepDownloading:
			return true
		}
	case screenMultiboot:
		if m.multiboot.step == mbStepIsoDir {
			return true
		}
	case screenVerify:
		switch m.verify.step {
		case verifyStepPath, verifyStepHash, verifyStepRunning:
			return true
		}
	case screenSafety:
		if m.safety.step == safetyStepIso {
			return true
		}
	case screenBenchmark:
		if m.benchmark.step == benchStepSize {
			return true
		}
	}
	return false
}

func (m model) sidebarTarget() float64 {
	switch m.screen {
	case screenWrite:
		return float64(m.dashboard.sidebarStep())
	case screenDownload:
		return float64(m.download.sidebarStep())
	case screenMultiboot:
		return float64(m.multiboot.sidebarStep())
	case screenVerify:
		return float64(m.verify.sidebarStep())
	case screenSafety:
		return float64(m.safety.sidebarStep())
	case screenBenchmark:
		return float64(m.benchmark.sidebarStep())
	}
	return 0
}

func (m model) progTarget() float64 {
	var step, total int
	switch m.screen {
	case screenWrite:
		step = m.dashboard.sidebarStep()
		total = len(dashSteps)
	case screenDownload:
		step = m.download.sidebarStep()
		total = len(downloadSteps)
	case screenMultiboot:
		step = m.multiboot.sidebarStep()
		total = len(multibootSteps)
	case screenVerify:
		step = m.verify.sidebarStep()
		total = len(verifySteps)
	case screenSafety:
		step = m.safety.sidebarStep()
		total = len(safetySteps)
	case screenBenchmark:
		step = m.benchmark.sidebarStep()
		total = len(benchSteps)
	}
	if total <= 1 {
		return 1
	}
	return float64(step) / float64(total-1)
}

func (m model) View() string {
	if m.quitting {
		return ""
	}

	tabIdx := int(m.screen)

	switch m.screen {
	case screenWrite:
		content := m.dashboard.viewContent(m.width, m.height)
		help := m.dashboard.helpText()
		return renderPage(pageOpts{
			steps:      dashSteps,
			step:       m.dashboard.sidebarStep(),
			content:    content,
			help:       help,
			w:          m.width,
			h:          m.height,
			frame:      m.frame,
			caretPos:   m.caretPos,
			progPos:    m.progPos,
			showBanner: true,
			sidebarHdr: "WRITE",
			tabIdx:     tabIdx,
			fullWidth:  true,
		})
	default:
		var steps []stepDef
		var step int
		var content, help, sidebarHdr string

		switch m.screen {
		case screenDownload:
			steps = downloadSteps
			step = m.download.sidebarStep()
			content = m.download.viewContent()
			help = m.download.helpText()
			sidebarHdr = "STEPS"
		case screenMultiboot:
			steps = multibootSteps
			step = m.multiboot.sidebarStep()
			content = m.multiboot.viewContent()
			help = m.multiboot.helpText()
			sidebarHdr = "STEPS"
		case screenVerify:
			steps = verifySteps
			step = m.verify.sidebarStep()
			content = m.verify.viewContent()
			help = m.verify.helpText()
			sidebarHdr = "STEPS"
		case screenSafety:
			steps = safetySteps
			step = m.safety.sidebarStep()
			content = m.safety.viewContent()
			help = m.safety.helpText()
			sidebarHdr = "STEPS"
		case screenBenchmark:
			steps = benchSteps
			step = m.benchmark.sidebarStep()
			content = m.benchmark.viewContent()
			help = m.benchmark.helpText()
			sidebarHdr = "STEPS"
		default:
			return ""
		}

		return renderPage(pageOpts{
			steps:      steps,
			step:       step,
			content:    content,
			help:       help,
			w:          m.width,
			h:          m.height,
			frame:      m.frame,
			caretPos:   m.caretPos,
			progPos:    m.progPos,
			showBanner: false,
			sidebarHdr: sidebarHdr,
			tabIdx:     tabIdx,
		})
	}
}
