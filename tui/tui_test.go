package main

import (
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/exp/teatest"
)

// --- Home screen unit tests ---

func TestHomeInitialState(t *testing.T) {
	m := newHomeModel()
	if m.cursor != 0 {
		t.Errorf("expected cursor at 0, got %d", m.cursor)
	}
	if len(m.items) != 6 {
		t.Errorf("expected 6 menu items, got %d", len(m.items))
	}
}

func TestHomeSteps(t *testing.T) {
	if len(homeSteps) != 6 {
		t.Errorf("expected 6 home steps, got %d", len(homeSteps))
	}
	if homeSteps[0].label != "Write ISO" {
		t.Errorf("expected first step 'Write ISO', got %q", homeSteps[0].label)
	}
}

func TestHomeViewContentPreview(t *testing.T) {
	m := newHomeModel()
	view := m.viewContent()
	if !strings.Contains(view, "bootable image") {
		t.Error("home preview missing 'bootable image' for Write ISO")
	}
	m.cursor = 1
	view = m.viewContent()
	if !strings.Contains(view, "Microsoft") {
		t.Error("home preview missing 'Microsoft' for Download")
	}
}

func TestHomeNavigateDown(t *testing.T) {
	m := newHomeModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("j")})
	if m.cursor != 1 {
		t.Errorf("expected cursor at 1 after j, got %d", m.cursor)
	}
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyDown})
	if m.cursor != 2 {
		t.Errorf("expected cursor at 2 after down, got %d", m.cursor)
	}
}

func TestHomeNavigateUp(t *testing.T) {
	m := newHomeModel()
	m.cursor = 3
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("k")})
	if m.cursor != 2 {
		t.Errorf("expected cursor at 2 after k, got %d", m.cursor)
	}
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyUp})
	if m.cursor != 1 {
		t.Errorf("expected cursor at 1 after up, got %d", m.cursor)
	}
}

func TestHomeDoesNotScrollPastTop(t *testing.T) {
	m := newHomeModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyUp})
	if m.cursor != 0 {
		t.Errorf("cursor moved past top: %d", m.cursor)
	}
}

func TestHomeSelectWrite(t *testing.T) {
	m := newHomeModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenWrite {
		t.Errorf("expected screenWrite, got %d", m.selected)
	}
}

func TestHomeSelectDownload(t *testing.T) {
	m := newHomeModel()
	m.cursor = 1
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenDownload {
		t.Errorf("expected screenDownload, got %d", m.selected)
	}
}

func TestHomeSelectMultiboot(t *testing.T) {
	m := newHomeModel()
	m.cursor = 2
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenMultiboot {
		t.Errorf("expected screenMultiboot, got %d", m.selected)
	}
}

func TestHomeSelectVerify(t *testing.T) {
	m := newHomeModel()
	m.cursor = 3
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenVerify {
		t.Errorf("expected screenVerify, got %d", m.selected)
	}
}

func TestHomeSelectSafety(t *testing.T) {
	m := newHomeModel()
	m.cursor = 4
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenSafety {
		t.Errorf("expected screenSafety, got %d", m.selected)
	}
}

func TestHomeSelectBenchmark(t *testing.T) {
	m := newHomeModel()
	m.cursor = 5
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.selected != screenBenchmark {
		t.Errorf("expected screenBenchmark, got %d", m.selected)
	}
}

// --- Top-level model unit tests ---

func TestModelInitialScreen(t *testing.T) {
	m := initialModel()
	if m.screen != screenHome {
		t.Errorf("expected screenHome, got %d", m.screen)
	}
}

func TestModelCtrlCQuits(t *testing.T) {
	m := initialModel()
	result, cmd := m.Update(tea.KeyMsg{Type: tea.KeyCtrlC})
	mod := result.(model)
	if !mod.quitting {
		t.Error("expected quitting=true after ctrl+c")
	}
	if cmd == nil {
		t.Error("expected Quit cmd after ctrl+c")
	}
}

func TestModelWindowResize(t *testing.T) {
	m := initialModel()
	result, _ := m.Update(tea.WindowSizeMsg{Width: 120, Height: 40})
	mod := result.(model)
	if mod.width != 120 || mod.height != 40 {
		t.Errorf("expected 120x40, got %dx%d", mod.width, mod.height)
	}
}

func TestModelNavigateToWriteAndBack(t *testing.T) {
	m := initialModel()
	result, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	mod := result.(model)
	if mod.screen != screenWrite {
		t.Errorf("expected screenWrite after enter, got %d", mod.screen)
	}
	result, _ = mod.Update(tea.KeyMsg{Type: tea.KeyEscape})
	mod = result.(model)
	if mod.screen != screenHome {
		t.Errorf("expected screenHome after esc, got %d", mod.screen)
	}
}

func TestModelViewRendersPage(t *testing.T) {
	m := initialModel()
	m.width = 100
	m.height = 50
	view := m.View()
	if view == "" {
		t.Error("expected non-empty view")
	}
	if !strings.Contains(view, "Avvio") {
		t.Error("full view missing 'Avvio' header")
	}
	if !strings.Contains(view, "bootable USB") {
		t.Error("full view missing tagline")
	}
}

func TestModelViewWithoutDimensions(t *testing.T) {
	m := initialModel()
	view := m.View()
	if view == "" {
		t.Error("expected non-empty view without dimensions")
	}
}

func TestModelQuittingViewEmpty(t *testing.T) {
	m := initialModel()
	m.quitting = true
	if m.View() != "" {
		t.Error("expected empty view when quitting")
	}
}

func TestModelSidebarTarget(t *testing.T) {
	m := initialModel()
	m.home.cursor = 3
	if m.sidebarTarget() != 3 {
		t.Errorf("expected sidebar target 3, got %f", m.sidebarTarget())
	}
}

func TestModelProgTarget(t *testing.T) {
	m := initialModel()
	m.home.cursor = 0
	if m.progTarget() != 0 {
		t.Error("expected 0 progress at first step")
	}
}

// --- Write screen unit tests ---

func TestWriteInitialStep(t *testing.T) {
	m := newWriteModel()
	if m.step != writeStepIsoPath {
		t.Errorf("expected writeStepIsoPath, got %d", m.step)
	}
}

func TestWriteSteps(t *testing.T) {
	if len(writeSteps) != 7 {
		t.Errorf("expected 7 write steps, got %d", len(writeSteps))
	}
}

func TestWriteSidebarStep(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepIsoPath
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = writeStepScheme
	if m.sidebarStep() != 3 {
		t.Errorf("expected sidebar 3, got %d", m.sidebarStep())
	}
	m.step = writeStepDone
	if m.sidebarStep() != 6 {
		t.Errorf("expected sidebar 6, got %d", m.sidebarStep())
	}
}

func TestWriteViewContentIsoPath(t *testing.T) {
	m := newWriteModel()
	view := m.viewContent()
	if !strings.Contains(view, "ISO") {
		t.Error("iso path view missing 'ISO'")
	}
}

func TestWriteEmptyPathDoesNotAdvance(t *testing.T) {
	m := newWriteModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.step != writeStepIsoPath {
		t.Errorf("empty path should not advance, at step %d", m.step)
	}
}

func TestWriteEscReturns(t *testing.T) {
	m := newWriteModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEscape})
	if !m.done {
		t.Error("esc should set done=true")
	}
}

func TestWriteSchemeSelection(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepScheme
	m.schemeCursor = 0
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.scheme != "gpt" {
		t.Errorf("expected gpt, got %s", m.scheme)
	}

	m = newWriteModel()
	m.step = writeStepScheme
	m.schemeCursor = 1
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.scheme != "mbr" {
		t.Errorf("expected mbr, got %s", m.scheme)
	}
}

func TestWriteBypassToggle(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepBypass
	m.isWin11 = true
	m.bypass = false
	m.bypassCursor = bypassFieldTPM

	m, _ = m.Update(tea.KeyMsg{Type: tea.KeySpace})
	if !m.bypass {
		t.Error("space should toggle bypass on")
	}
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeySpace})
	if m.bypass {
		t.Error("space should toggle bypass off")
	}
}

func TestWriteTargetPathImage(t *testing.T) {
	m := newWriteModel()
	m.useImage = true
	m.imgFormat = FormatQcow2
	path := m.targetPath()
	if path != "avvio-output.qcow2" {
		t.Errorf("expected avvio-output.qcow2, got %s", path)
	}
}

func TestWriteTargetPathRaw(t *testing.T) {
	m := newWriteModel()
	m.useImage = true
	m.imgFormat = FormatRaw
	path := m.targetPath()
	if path != "avvio-output.img" {
		t.Errorf("expected avvio-output.img, got %s", path)
	}
}

func TestWriteConfirmNoReturns(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepConfirm
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("n")})
	if !m.done {
		t.Error("n on confirm should set done=true")
	}
}

func TestWriteInfoView(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepInfo
	m.isoInfo = &IsoInfo{
		VolumeID:   "TESTISO",
		VolumeSize: 4 * 1024 * 1024 * 1024,
		BootType:   "UEFI",
		IsHybrid:   true,
		HasEfi:     true,
		OsDetect:   []byte(`"Unknown"`),
	}
	view := m.viewContent()
	if !strings.Contains(view, "TESTISO") {
		t.Error("info view missing volume ID")
	}
	if !strings.Contains(view, "UEFI") {
		t.Error("info view missing boot type")
	}
}

func TestWriteDoneViewSuccess(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepDone
	m.resultOutput = "Written 4.7 GB"
	view := m.viewContent()
	if !strings.Contains(view, "complete") {
		t.Error("done view missing success message")
	}
}

func TestWriteDoneViewError(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepDone
	m.resultErr = "device busy"
	view := m.viewContent()
	if !strings.Contains(view, "failed") {
		t.Error("done view missing error message")
	}
}

func TestWriteHelpText(t *testing.T) {
	m := newWriteModel()
	m.step = writeStepIsoPath
	if m.helpText() == "" {
		t.Error("iso path step should have help text")
	}
	m.step = writeStepLoading
	if m.helpText() != "" {
		t.Error("loading step should have empty help text")
	}
}

// --- Download screen unit tests ---

func TestDownloadInitialStep(t *testing.T) {
	m := newDownloadModel()
	if m.step != dlStepEdition {
		t.Errorf("expected dlStepEdition, got %d", m.step)
	}
}

func TestDownloadSteps(t *testing.T) {
	if len(downloadSteps) != 5 {
		t.Errorf("expected 5 download steps, got %d", len(downloadSteps))
	}
}

func TestDownloadSidebarStep(t *testing.T) {
	m := newDownloadModel()
	m.step = dlStepEdition
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = dlStepDone
	if m.sidebarStep() != 4 {
		t.Errorf("expected sidebar 4, got %d", m.sidebarStep())
	}
}

func TestDownloadViewContentEditions(t *testing.T) {
	m := newDownloadModel()
	view := m.viewContent()
	if !strings.Contains(view, "win11") {
		t.Error("edition view missing win11")
	}
}

func TestDownloadEditionSelect(t *testing.T) {
	m := newDownloadModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.step != dlStepArch {
		t.Errorf("expected dlStepArch after edition select, got %d", m.step)
	}
	if m.edition != "win11" {
		t.Errorf("expected win11, got %s", m.edition)
	}
}

func TestDownloadArchSelect(t *testing.T) {
	m := newDownloadModel()
	m.step = dlStepArch
	m.archCursor = 1
	view := m.viewContent()
	if !strings.Contains(view, "ARM 64-bit") {
		t.Error("arch view missing arm64 description")
	}
}

func TestDownloadConfirmView(t *testing.T) {
	m := newDownloadModel()
	m.step = dlStepConfirm
	m.edition = "win11"
	m.arch = "x64"
	m.lang = "English"
	m.outputDir = "."
	view := m.viewContent()
	if !strings.Contains(view, "win11") {
		t.Error("confirm view missing edition")
	}
	if !strings.Contains(view, "English") {
		t.Error("confirm view missing language")
	}
}

// --- Verify screen unit tests ---

func TestVerifyInitialStep(t *testing.T) {
	m := newVerifyModel()
	if m.step != verifyStepPath {
		t.Errorf("expected verifyStepPath, got %d", m.step)
	}
}

func TestVerifySteps(t *testing.T) {
	if len(verifySteps) != 2 {
		t.Errorf("expected 2 verify steps, got %d", len(verifySteps))
	}
}

func TestVerifySidebarStep(t *testing.T) {
	m := newVerifyModel()
	m.step = verifyStepPath
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = verifyStepResult
	if m.sidebarStep() != 1 {
		t.Errorf("expected sidebar 1, got %d", m.sidebarStep())
	}
}

func TestVerifyViewContentPath(t *testing.T) {
	m := newVerifyModel()
	view := m.viewContent()
	if !strings.Contains(view, "ISO") {
		t.Error("verify path view missing 'ISO'")
	}
}

func TestVerifyEmptyPathDoesNotAdvance(t *testing.T) {
	m := newVerifyModel()
	m, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if m.step != verifyStepPath {
		t.Error("empty path should not advance")
	}
}

func TestVerifyResultOk(t *testing.T) {
	m := newVerifyModel()
	m.step = verifyStepResult
	m.resultOk = true
	m.result = "SHA-256: abc123"
	view := m.viewContent()
	if !strings.Contains(view, "verified") {
		t.Error("result view missing verified message")
	}
}

func TestVerifyResultMismatch(t *testing.T) {
	m := newVerifyModel()
	m.step = verifyStepResult
	m.resultOk = false
	m.result = "mismatch"
	view := m.viewContent()
	if !strings.Contains(view, "mismatch") {
		t.Error("result view missing mismatch message")
	}
}

// --- Benchmark screen unit tests ---

func TestBenchmarkInitialStep(t *testing.T) {
	m := newBenchmarkModel()
	if m.step != benchStepSize {
		t.Errorf("expected benchStepSize, got %d", m.step)
	}
}

func TestBenchmarkSteps(t *testing.T) {
	if len(benchSteps) != 2 {
		t.Errorf("expected 2 bench steps, got %d", len(benchSteps))
	}
}

func TestBenchmarkSidebarStep(t *testing.T) {
	m := newBenchmarkModel()
	m.step = benchStepSize
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = benchStepResult
	if m.sidebarStep() != 1 {
		t.Errorf("expected sidebar 1, got %d", m.sidebarStep())
	}
}

func TestBenchmarkViewContentSize(t *testing.T) {
	m := newBenchmarkModel()
	view := m.viewContent()
	if !strings.Contains(view, "MB") {
		t.Error("size view missing 'MB'")
	}
}

func TestBenchmarkResultView(t *testing.T) {
	m := newBenchmarkModel()
	m.step = benchStepResult
	m.result = "Scalar: 500 MB/s\nSIMD: 2000 MB/s"
	view := m.viewContent()
	if !strings.Contains(view, "complete") {
		t.Error("result view missing complete message")
	}
	if !strings.Contains(view, "SIMD") {
		t.Error("result view missing benchmark data")
	}
}

func TestBenchmarkResultError(t *testing.T) {
	m := newBenchmarkModel()
	m.step = benchStepResult
	m.resultErr = "binary not found"
	view := m.viewContent()
	if !strings.Contains(view, "failed") {
		t.Error("result view missing failed message")
	}
}

// --- Multiboot screen unit tests ---

func TestMultibootInitialStep(t *testing.T) {
	m := newMultibootModel()
	if m.step != mbStepIsoDir {
		t.Errorf("expected mbStepIsoDir, got %d", m.step)
	}
}

func TestMultibootSteps(t *testing.T) {
	if len(multibootSteps) != 3 {
		t.Errorf("expected 3 multiboot steps, got %d", len(multibootSteps))
	}
}

func TestMultibootSidebarStep(t *testing.T) {
	m := newMultibootModel()
	m.step = mbStepIsoDir
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = mbStepPlan
	if m.sidebarStep() != 2 {
		t.Errorf("expected sidebar 2, got %d", m.sidebarStep())
	}
}

func TestMultibootViewContentIsoDir(t *testing.T) {
	m := newMultibootModel()
	view := m.viewContent()
	if !strings.Contains(view, "ISO") {
		t.Error("iso dir view missing 'ISO'")
	}
}

func TestMultibootSchemeSelect(t *testing.T) {
	m := newMultibootModel()
	m.step = mbStepScheme
	view := m.viewContent()
	if !strings.Contains(view, "GPT") {
		t.Error("scheme view missing GPT")
	}
	if !strings.Contains(view, "MBR") {
		t.Error("scheme view missing MBR")
	}
}

func TestMultibootPlanViewEmpty(t *testing.T) {
	m := newMultibootModel()
	m.step = mbStepPlan
	m.plan = nil
	view := m.viewContent()
	if !strings.Contains(view, "No plan") {
		t.Error("plan view missing empty state")
	}
}

// --- Safety screen unit tests ---

func TestSafetyInitialStep(t *testing.T) {
	m := newSafetyModel()
	if m.step != safetyStepDevice {
		t.Errorf("expected safetyStepDevice, got %d", m.step)
	}
}

func TestSafetySteps(t *testing.T) {
	if len(safetySteps) != 2 {
		t.Errorf("expected 2 safety steps, got %d", len(safetySteps))
	}
}

func TestSafetySidebarStep(t *testing.T) {
	m := newSafetyModel()
	m.step = safetyStepDevice
	if m.sidebarStep() != 0 {
		t.Errorf("expected sidebar 0, got %d", m.sidebarStep())
	}
	m.step = safetyStepResult
	if m.sidebarStep() != 1 {
		t.Errorf("expected sidebar 1, got %d", m.sidebarStep())
	}
}

func TestSafetyNoDevices(t *testing.T) {
	m := newSafetyModel()
	view := m.viewContent()
	if !strings.Contains(view, "No devices") {
		t.Error("device view missing empty state")
	}
}

func TestSafetyResultSafe(t *testing.T) {
	m := newSafetyModel()
	m.step = safetyStepResult
	m.devices = []BlockDevice{{Path: "/dev/sda", Name: "sda", Size: 16 * 1024 * 1024 * 1024}}
	m.risk = &DriveRisk{Level: "Safe"}
	view := m.viewContent()
	if !strings.Contains(view, "SAFE") {
		t.Error("result view missing SAFE")
	}
}

func TestSafetyResultDangerous(t *testing.T) {
	m := newSafetyModel()
	m.step = safetyStepResult
	m.devices = []BlockDevice{{Path: "/dev/sda", Name: "sda", Size: 500 * 1024 * 1024 * 1024}}
	m.risk = &DriveRisk{Level: "Dangerous", Warnings: []string{"System disk"}, Blocked: true}
	view := m.viewContent()
	if !strings.Contains(view, "DANGEROUS") {
		t.Error("result view missing DANGEROUS")
	}
	if !strings.Contains(view, "System disk") {
		t.Error("result view missing warning text")
	}
	if !strings.Contains(view, "force") {
		t.Error("result view missing force override message")
	}
}

// --- Style / render helper tests ---

func TestRenderPage(t *testing.T) {
	out := renderPage(pageOpts{
		steps:      []stepDef{{"Step A", "sub A"}, {"Step B", "sub B"}},
		step:       0,
		content:    "test body",
		help:       "enter select  esc back",
		w:          100,
		h:          30,
		frame:      0,
		caretPos:   0,
		progPos:    0,
		showBanner: false,
		sidebarHdr: "STEPS",
	})
	if !strings.Contains(out, "Step A") {
		t.Error("renderPage missing step label")
	}
	if !strings.Contains(out, "test body") {
		t.Error("renderPage missing content")
	}
	if !strings.Contains(out, "Avvio") {
		t.Error("renderPage missing header")
	}
}

func TestProgressBar(t *testing.T) {
	bar := progressBar(0.5, 20)
	if len(bar) == 0 {
		t.Error("progress bar should not be empty")
	}
	full := progressBar(1.0, 20)
	if !strings.Contains(full, "█") {
		t.Error("full progress bar should contain full blocks")
	}
	empty := progressBar(0.0, 20)
	if !strings.Contains(empty, "░") {
		t.Error("empty progress bar should contain trough chars")
	}
}

func TestBanner(t *testing.T) {
	out := banner(0)
	if !strings.Contains(out, "██") {
		t.Error("banner should contain block chars")
	}
}

func TestNeonRamp(t *testing.T) {
	if len(neonRamp) != 60 {
		t.Errorf("expected 60-step ramp, got %d", len(neonRamp))
	}
}

func TestRenderMenuItem(t *testing.T) {
	active := renderMenuItem(0, 0, "Selected")
	if !strings.Contains(active, "▸") {
		t.Error("active menu item missing arrow")
	}
	if !strings.Contains(active, "Selected") {
		t.Error("active menu item missing label")
	}

	inactive := renderMenuItem(0, 1, "Other")
	if strings.Contains(inactive, "▸") {
		t.Error("inactive menu item should not have arrow")
	}
}

func TestRenderKeyVal(t *testing.T) {
	out := renderKeyVal("Size:", "4.7 GB")
	if !strings.Contains(out, "Size:") {
		t.Error("key-val missing key")
	}
	if !strings.Contains(out, "4.7 GB") {
		t.Error("key-val missing value")
	}
}

func TestBoolYesNo(t *testing.T) {
	if boolYesNo(true) != "yes" {
		t.Error("expected yes")
	}
	if boolYesNo(false) != "no" {
		t.Error("expected no")
	}
}

func TestClamp01(t *testing.T) {
	if clamp01(-1) != 0 {
		t.Error("clamp01(-1) should be 0")
	}
	if clamp01(2) != 1 {
		t.Error("clamp01(2) should be 1")
	}
	if clamp01(0.5) != 0.5 {
		t.Error("clamp01(0.5) should be 0.5")
	}
}

func TestMaxInt(t *testing.T) {
	if maxInt(3, 5) != 5 {
		t.Error("maxInt(3,5) should be 5")
	}
	if maxInt(7, 2) != 7 {
		t.Error("maxInt(7,2) should be 7")
	}
}

func TestRenderHelpKeys(t *testing.T) {
	out := renderHelpKeys("enter select  esc back")
	if !strings.Contains(out, "enter") {
		t.Error("help keys missing 'enter'")
	}
}

func TestRenderSidebar(t *testing.T) {
	steps := []stepDef{{"A", "sub-a"}, {"B", "sub-b"}}
	out := renderSidebar(steps, 0, 0.0, "MENU")
	if !strings.Contains(out, "A") {
		t.Error("sidebar missing step A")
	}
	if !strings.Contains(out, "B") {
		t.Error("sidebar missing step B")
	}
}

// --- teatest integration tests ---

func TestTeatestHomeRender(t *testing.T) {
	m := initialModel()
	tm := teatest.NewTestModel(t, m, teatest.WithInitialTermSize(100, 40))

	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "Avvio")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	tm.WaitFinished(t, teatest.WithFinalTimeout(3*time.Second))
}

func TestTeatestNavigateToWriteAndBack(t *testing.T) {
	m := initialModel()
	tm := teatest.NewTestModel(t, m, teatest.WithInitialTermSize(100, 40))

	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "MENU")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyEnter})
	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "ISO Path")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyEscape})
	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "MENU")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	tm.WaitFinished(t, teatest.WithFinalTimeout(3*time.Second))
}

func TestTeatestNavigateToBenchmark(t *testing.T) {
	m := initialModel()
	tm := teatest.NewTestModel(t, m, teatest.WithInitialTermSize(100, 40))

	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "Avvio")
	}, teatest.WithDuration(3*time.Second))

	for i := 0; i < 5; i++ {
		tm.Send(tea.KeyMsg{Type: tea.KeyDown})
	}
	tm.Send(tea.KeyMsg{Type: tea.KeyEnter})

	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "Configure")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyEscape})
	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "MENU")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	tm.WaitFinished(t, teatest.WithFinalTimeout(3*time.Second))
}

func TestTeatestCtrlCQuits(t *testing.T) {
	m := initialModel()
	tm := teatest.NewTestModel(t, m, teatest.WithInitialTermSize(100, 40))

	teatest.WaitFor(t, tm.Output(), func(bts []byte) bool {
		return strings.Contains(string(bts), "Avvio")
	}, teatest.WithDuration(3*time.Second))

	tm.Send(tea.KeyMsg{Type: tea.KeyCtrlC})
	tm.WaitFinished(t, teatest.WithFinalTimeout(3*time.Second))
}

// --- Scanner tests ---

func TestCleanPastedPath(t *testing.T) {
	tests := []struct {
		input string
		want  string
	}{
		{`"/path/to/file.iso"`, "/path/to/file.iso"},
		{`'/path/to/file.iso'`, "/path/to/file.iso"},
		{"file:///path/to/file.iso", "/path/to/file.iso"},
		{`/path/to/my\ file.iso`, "/path/to/my file.iso"},
		{"  /path/to/file.iso  ", "/path/to/file.iso"},
	}
	for _, tt := range tests {
		got := cleanPastedPath(tt.input)
		if got != tt.want {
			t.Errorf("cleanPastedPath(%q) = %q, want %q", tt.input, got, tt.want)
		}
	}
}

func TestFormatFileSize(t *testing.T) {
	tests := []struct {
		bytes int64
		want  string
	}{
		{5 * 1024 * 1024 * 1024, "5.0 GB"},
		{512 * 1024 * 1024, "512 MB"},
		{100 * 1024, "100 KB"},
	}
	for _, tt := range tests {
		got := formatFileSize(tt.bytes)
		if got != tt.want {
			t.Errorf("formatFileSize(%d) = %q, want %q", tt.bytes, got, tt.want)
		}
	}
}

func TestScanDirs(t *testing.T) {
	dirs := scanDirs()
	if len(dirs) == 0 {
		t.Error("scanDirs should return at least one directory")
	}
	seen := make(map[string]bool)
	for _, d := range dirs {
		if seen[d] {
			t.Errorf("duplicate directory: %s", d)
		}
		seen[d] = true
	}
}

func TestShortenDir(t *testing.T) {
	shortened := shortenDir("/tmp")
	if shortened != "/tmp" {
		t.Errorf("shortenDir(/tmp) = %q, want /tmp", shortened)
	}
}

func TestRenderTabBar(t *testing.T) {
	bar := renderTabBar(0, 100)
	if !strings.Contains(bar, "Write") {
		t.Error("tab bar missing Write label")
	}
	if !strings.Contains(bar, "Download") {
		t.Error("tab bar missing Download label")
	}
	if !strings.Contains(bar, "Benchmark") {
		t.Error("tab bar missing Benchmark label")
	}
}

// --- Type helper tests ---

func TestBlockDeviceLabel(t *testing.T) {
	tests := []struct {
		dev  BlockDevice
		want string
	}{
		{BlockDevice{Vendor: "Samsung", Model: "Flash Drive", Name: "sda"}, "Samsung Flash Drive"},
		{BlockDevice{Model: "USB Disk", Name: "sdb"}, "USB Disk"},
		{BlockDevice{Name: "sdc"}, "sdc"},
		{BlockDevice{Vendor: "  Spaced  ", Model: "  Model  ", Name: "sdd"}, "Spaced Model"},
	}
	for _, tt := range tests {
		got := tt.dev.Label()
		if got != tt.want {
			t.Errorf("Label(%+v) = %q, want %q", tt.dev, got, tt.want)
		}
	}
}

func TestBlockDeviceSizeGB(t *testing.T) {
	dev := BlockDevice{Size: 16 * 1024 * 1024 * 1024}
	gb := dev.SizeGB()
	if gb < 15.9 || gb > 16.1 {
		t.Errorf("expected ~16 GB, got %.2f", gb)
	}
}

func TestImageFormatStringAndLabel(t *testing.T) {
	tests := []struct {
		f    ImageFormat
		str  string
		desc string
	}{
		{FormatRaw, "raw", "Raw (.img)"},
		{FormatVhd, "vhd", "VHD (Hyper-V)"},
		{FormatVmdk, "vmdk", "VMDK (VMware)"},
		{FormatQcow2, "qcow2", "QCOW2 (QEMU/Proxmox)"},
		{FormatVhdx, "vhdx", "VHDX (Hyper-V Gen2)"},
	}
	for _, tt := range tests {
		if tt.f.String() != tt.str {
			t.Errorf("String(%d) = %q, want %q", tt.f, tt.f.String(), tt.str)
		}
		if tt.f.Label() != tt.desc {
			t.Errorf("Label(%d) = %q, want %q", tt.f, tt.f.Label(), tt.desc)
		}
	}
}

func TestAllFormatsLength(t *testing.T) {
	if len(AllFormats) != 5 {
		t.Errorf("expected 5 formats, got %d", len(AllFormats))
	}
}

func TestIsoInfoIsWindows11(t *testing.T) {
	info := &IsoInfo{OsDetect: []byte(`{"Windows":{"is_win11":true}}`)}
	if !info.IsWindows11() {
		t.Error("expected IsWindows11=true")
	}

	info2 := &IsoInfo{OsDetect: []byte(`{"Windows":{"is_win11":false}}`)}
	if info2.IsWindows11() {
		t.Error("expected IsWindows11=false")
	}

	info3 := &IsoInfo{OsDetect: []byte(`{"Linux":{"distro":"Ubuntu"}}`)}
	if info3.IsWindows11() {
		t.Error("expected IsWindows11=false for Linux")
	}
}

func TestIsoInfoOsString(t *testing.T) {
	tests := []struct {
		json string
		want string
	}{
		{`{"Windows":{"version":"10","is_win11":false}}`, "Windows 10"},
		{`{"Windows":{"version":"11","is_win11":true}}`, "Windows 11 (Win11)"},
		{`{"Linux":{"distro":"Ubuntu"}}`, "Linux (Ubuntu)"},
		{`"Unknown"`, "Unknown"},
	}
	for _, tt := range tests {
		info := &IsoInfo{OsDetect: []byte(tt.json)}
		got := info.OsString()
		if got != tt.want {
			t.Errorf("OsString(%s) = %q, want %q", tt.json, got, tt.want)
		}
	}
}
