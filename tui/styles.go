package main

import (
	"fmt"
	"math"
	"strings"

	"github.com/charmbracelet/lipgloss"
	colorful "github.com/lucasb-eyer/go-colorful"
)

// Tokyo Night palette (tokyo-night.terminal)
const (
	cBg      = "#1a1b26" // page canvas
	cSurface = "#24283b" // card surface
	cSel     = "#33467c" // selected-row pill
	cInk     = "#c0caf5" // headings / values
	cBody    = "#a9b1d6" // body text
	cMuted   = "#565f89" // captions / secondary
	cLine    = "#3b4261" // borders / bar troughs
	cBlue    = "#7aa2f7" // primary accent
	cCyan    = "#7dcfff" // secondary accent
	cTeal    = "#2ac3de"
	cPurple  = "#bb9af7"
	cGreen   = "#9ece6a" // ok
	cRed     = "#f7768e" // refused / error
	cOrange  = "#e0af68" // required / warning

	menuCol = 26
)

var (
	surface = lipgloss.Color(cSurface)

	base = lipgloss.NewStyle().Background(surface)
	page = lipgloss.NewStyle().Background(lipgloss.Color(cBg))

	sHead = base.Foreground(lipgloss.Color(cInk)).Bold(true)
	sSub  = base.Foreground(lipgloss.Color(cMuted))
	sBody = base.Foreground(lipgloss.Color(cBody))
	sInk  = base.Foreground(lipgloss.Color(cBody))
	sKey  = base.Foreground(lipgloss.Color(cInk)).Bold(true)

	sAccent = base.Foreground(lipgloss.Color(cBlue))
	sOK     = base.Foreground(lipgloss.Color(cGreen))
	sNo     = base.Foreground(lipgloss.Color(cRed)).Bold(true)
	sWarn   = base.Foreground(lipgloss.Color(cOrange))

	sPill = base.Foreground(lipgloss.Color(cInk)).Background(lipgloss.Color(cSel)).Bold(true)
	sItem = base.Foreground(lipgloss.Color(cBody))

	onBg     = lipgloss.NewStyle().Background(lipgloss.Color(cBg))
	sBgMuted = onBg.Foreground(lipgloss.Color(cMuted))
	sBgAcc   = onBg.Foreground(lipgloss.Color(cBlue))
	sBgInk   = onBg.Foreground(lipgloss.Color(cInk)).Bold(true)
	sBgCyan  = onBg.Foreground(lipgloss.Color(cCyan)).Bold(true)

	menuBx = base.Border(lipgloss.RoundedBorder()).BorderForeground(lipgloss.Color(cLine)).
		BorderBackground(surface).Padding(1, 1).MarginRight(1)
	contBx = base.Border(lipgloss.RoundedBorder()).BorderForeground(lipgloss.Color(cLine)).
		BorderBackground(surface).Padding(1, 3)
	barBx = onBg.Padding(0, 1)

	// aliases used by view functions
	errorStyle   = sNo
	cautionStyle = sWarn
	successStyle = sOK
	dimStyle     = sSub
	normalStyle  = sBody
	selectedStyle = sKey
	descStyle    = sSub
	valueStyle   = sKey
	accentStyle  = sAccent
	helpStyle    = sBgMuted
	boxStyle     = base.Border(lipgloss.RoundedBorder()).BorderForeground(lipgloss.Color(cLine)).
			BorderBackground(surface).Padding(1, 2)
	labelStyle = base.Foreground(lipgloss.Color(cMuted)).Width(20)
)

var neonRamp = buildRamp([]string{cBlue, cCyan, cTeal, cPurple, cBlue}, 60)

func buildRamp(stops []string, n int) []lipgloss.Color {
	cols := make([]colorful.Color, len(stops))
	for i, s := range stops {
		c, _ := colorful.Hex(s)
		cols[i] = c
	}
	out := make([]lipgloss.Color, n)
	segs := len(cols) - 1
	for i := 0; i < n; i++ {
		t := float64(i) / float64(n) * float64(segs)
		seg := int(t)
		if seg >= segs {
			seg = segs - 1
		}
		local := t - float64(seg)
		blended := cols[seg].BlendHcl(cols[seg+1], local).Clamped()
		out[i] = lipgloss.Color(blended.Hex())
	}
	return out
}

type stepDef struct {
	label string
	sub   string
}

type pageOpts struct {
	steps      []stepDef
	step       int
	content    string
	help       string
	w, h       int
	frame      int
	caretPos   float64
	progPos    float64
	showBanner bool
	sidebarHdr string
	tabIdx     int
	fullWidth  bool
}

func renderPage(opts pageOpts) string {
	w := opts.w
	if w == 0 {
		w = 100
	}
	h := opts.h
	if h == 0 {
		h = 30
	}

	header := renderHeader(opts)
	footer := renderFooter(opts)
	bodyH := h - lipgloss.Height(header) - lipgloss.Height(footer)
	if bodyH < 10 {
		bodyH = 10
	}

	var main string
	if opts.fullWidth {
		contentCol := w - 2
		if contentCol < 42 {
			contentCol = 42
		}
		contentPanel := contBx.Width(contentCol).Height(bodyH).Render(opts.content)
		main = contentPanel
	} else {
		sidebar := renderSidebar(opts.steps, opts.step, opts.caretPos, opts.sidebarHdr)
		menuPanel := menuBx.Width(menuCol - 3).Height(bodyH).Render(sidebar)

		contentCol := w - menuCol
		if contentCol < 42 {
			contentCol = 42
		}
		contentInner := contentCol - 8
		cur := opts.steps[opts.step]
		crumb := sSub.Render(fmt.Sprintf("Step %d of %d", opts.step+1, len(opts.steps)))
		title := sHead.Render(cur.label) + sSub.Render("    ") + crumb
		sub := sSub.Render(cur.sub)
		rule := base.Foreground(lipgloss.Color(cLine)).Render(strings.Repeat("─", maxInt(0, contentInner)))
		bodyText := title + "\n" + sub + "\n" + rule + "\n\n" + opts.content
		contentPanel := contBx.Width(contentCol - 2).Height(bodyH).Render(bodyText)

		main = lipgloss.JoinHorizontal(lipgloss.Top, menuPanel, contentPanel)
	}
	frame := lipgloss.JoinVertical(lipgloss.Left, header, main, footer)
	return page.Width(w).Height(h).Render(frame)
}

func renderHeader(opts pageOpts) string {
	w := opts.w
	tagline := sBgInk.Render("Avvio") +
		sBgMuted.Render("  ·  bootable USB creator  ·  ") +
		sBgCyan.Render("Linux & macOS")

	tabBar := ""
	if opts.tabIdx >= 0 {
		tabBar = renderTabBar(opts.tabIdx, w)
	}

	if !opts.showBanner || w < 70 {
		header := barBx.Width(w).Render(tagline)
		if tabBar != "" {
			return lipgloss.JoinVertical(lipgloss.Left, header, tabBar)
		}
		return header
	}
	art := onBg.Width(w).Render(banner(opts.frame))
	gap := onBg.Width(w).Render("")
	tag := barBx.Width(w).Render(tagline)
	if tabBar != "" {
		return lipgloss.JoinVertical(lipgloss.Left, art, gap, tag, tabBar)
	}
	return lipgloss.JoinVertical(lipgloss.Left, art, gap, tag)
}

func renderFooter(opts pageOpts) string {
	w := opts.w
	pct := fmt.Sprintf("  %d of %d", opts.step+1, len(opts.steps))
	barW := w - 2 - lipgloss.Width(pct)
	if barW < 10 {
		barW = 10
	}
	bar := progressBar(clamp01(opts.progPos), barW)
	progress := barBx.Width(w).Render(bar + sBgMuted.Render(pct))

	keys := sBgAcc.Render("↑↓") + sBgMuted.Render(" move") + sBgMuted.Render("    ") +
		sBgAcc.Render("enter") + sBgMuted.Render(" select") + sBgMuted.Render("    ") +
		sBgAcc.Render("esc") + sBgMuted.Render(" back") + sBgMuted.Render("    ") +
		sBgAcc.Render("q") + sBgMuted.Render(" quit")
	if opts.help != "" {
		keys = renderHelpKeys(opts.help)
	}

	return lipgloss.JoinVertical(lipgloss.Left,
		progress,
		barBx.Width(w).Render(keys),
	)
}

func renderHelpKeys(help string) string {
	parts := strings.Fields(help)
	var b strings.Builder
	isKey := true
	for i, p := range parts {
		if isKey {
			b.WriteString(sBgAcc.Render(p))
			isKey = false
		} else {
			b.WriteString(sBgMuted.Render(" " + p))
			if i < len(parts)-1 {
				b.WriteString(sBgMuted.Render("    "))
			}
			isKey = true
		}
	}
	return b.String()
}

func renderSidebar(steps []stepDef, sel int, caretPos float64, hdr string) string {
	const labelW = menuCol - 10
	var b strings.Builder
	b.WriteString(sSub.Render(hdr) + "\n\n")
	for i, s := range steps {
		d := math.Abs(float64(i) - caretPos)
		intensity := 1 - d
		var caret string
		if intensity > 0 {
			trough, _ := colorful.Hex(cSurface)
			glow, _ := colorful.Hex(cBlue)
			c := trough.BlendHcl(glow, clamp01(intensity)).Clamped()
			caret = base.Foreground(lipgloss.Color(c.Hex())).Render("▍")
		} else {
			caret = base.Render(" ")
		}

		label := fmt.Sprintf(" %d  %-*s", i+1, labelW, s.label)
		var row string
		if i == sel {
			row = sPill.Render(label)
		} else {
			row = sItem.Render(label)
		}
		b.WriteString(caret + row + "\n\n")
	}
	return strings.TrimRight(b.String(), "\n")
}

func progressBar(frac float64, width int) string {
	if width < 1 {
		width = 1
	}
	const eighths = " ▏▎▍▌▋▊▉█"
	total := frac * float64(width)
	full := int(total)
	rem := total - float64(full)

	var b strings.Builder
	for i := 0; i < width; i++ {
		switch {
		case i < full:
			c := neonRamp[(i*len(neonRamp)/width)%len(neonRamp)]
			b.WriteString(onBg.Foreground(c).Render("█"))
		case i == full && rem > 0:
			idx := int(rem*8 + 0.5)
			if idx < 1 {
				idx = 1
			}
			if idx > 8 {
				idx = 8
			}
			r := []rune(eighths)[idx]
			b.WriteString(onBg.Foreground(lipgloss.Color(cBlue)).Render(string(r)))
		default:
			b.WriteString(onBg.Foreground(lipgloss.Color(cLine)).Render("░"))
		}
	}
	return b.String()
}

// pixel-font wordmark
var glyphs = map[rune][5]string{
	'a': {"01110", "10001", "11111", "10001", "10001"},
	'v': {"10001", "10001", "01010", "01010", "00100"},
	'i': {"11111", "00100", "00100", "00100", "11111"},
	'o': {"01110", "10001", "10001", "10001", "01110"},
}

func banner(frame int) string {
	const word = "avvio"
	rows := [5]strings.Builder{}
	col := 0
	for li, ch := range word {
		g := glyphs[ch]
		for r := 0; r < 5; r++ {
			for c := 0; c < 5; c++ {
				if g[r][c] == '1' {
					color := neonRamp[(col+c+frame)%len(neonRamp)]
					rows[r].WriteString(onBg.Foreground(color).Render("██"))
				} else {
					rows[r].WriteString(onBg.Render("  "))
				}
			}
			if li < len(word)-1 {
				rows[r].WriteString(onBg.Render("  "))
			}
		}
		col += 6
	}
	lines := make([]string, 5)
	for r := 0; r < 5; r++ {
		lines[r] = rows[r].String()
	}
	return barBx.Render(lipgloss.JoinVertical(lipgloss.Left, lines...))
}

// tab bar

type tabDef struct {
	key   string
	label string
}

var tabs = []tabDef{
	{"1", "Write"},
	{"2", "Download"},
	{"3", "Multi-boot"},
	{"4", "Verify"},
	{"5", "Safety"},
	{"6", "Benchmark"},
}

func renderTabBar(active int, w int) string {
	var b strings.Builder
	for i, t := range tabs {
		label := fmt.Sprintf(" %s %s ", t.key, t.label)
		if i == active {
			b.WriteString(onBg.Foreground(lipgloss.Color(cBg)).Background(lipgloss.Color(cBlue)).Bold(true).Render(label))
		} else {
			b.WriteString(onBg.Foreground(lipgloss.Color(cMuted)).Render(label))
		}
		if i < len(tabs)-1 {
			b.WriteString(onBg.Foreground(lipgloss.Color(cLine)).Render("│"))
		}
	}
	barContent := b.String()
	return barBx.Width(w).Render(barContent)
}

// helpers

func pad(n int) string { return base.Render(strings.Repeat(" ", n)) }

func renderKeyVal(key, val string) string {
	return pad(2) + sKey.Render(fmt.Sprintf("%-16s", key)) + sBody.Render(val)
}

func renderMenuItem(cursor, i int, label string) string {
	if cursor == i {
		return sAccent.Render("▸ ") + sKey.Render(label)
	}
	return pad(2) + sBody.Render(label)
}

func renderMenuItemDesc(cursor, i int, label, desc string) string {
	var b strings.Builder
	if cursor == i {
		b.WriteString(sAccent.Render("▸ ") + sKey.Render(label))
		if desc != "" {
			b.WriteString("\n" + pad(4) + sSub.Render(desc))
		}
	} else {
		b.WriteString(pad(2) + sBody.Render(label))
		if desc != "" {
			b.WriteString("\n" + pad(4) + sSub.Render(desc))
		}
	}
	return b.String()
}

func renderSeparator(width int) string {
	if width <= 0 {
		width = 46
	}
	return base.Foreground(lipgloss.Color(cLine)).Render(strings.Repeat("─", width))
}

func boolYesNo(v bool) string {
	if v {
		return "yes"
	}
	return "no"
}

func clamp01(f float64) float64 {
	if f < 0 {
		return 0
	}
	if f > 1 {
		return 1
	}
	return f
}

func maxInt(a, b int) int {
	if a > b {
		return a
	}
	return b
}
