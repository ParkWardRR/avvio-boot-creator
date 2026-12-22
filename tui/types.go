package main

import "encoding/json"

type IsoInfo struct {
	VolumeID       string          `json:"volume_id"`
	SystemID       string          `json:"system_id"`
	VolumeSize     uint64          `json:"volume_size"`
	BlockSize      uint16          `json:"block_size"`
	IsBootable     bool            `json:"is_bootable"`
	IsHybrid       bool            `json:"is_hybrid"`
	HasEfi         bool            `json:"has_efi"`
	BootType       string          `json:"boot_type"`
	OsDetect       json.RawMessage `json:"os_detect"`
	Has4GBFile     bool            `json:"has_4gb_file"`
	InstallWimPath *string         `json:"install_wim_path"`
	InstallWimSize uint64          `json:"install_wim_size"`
	Files          []IsoFile       `json:"files"`
}

func (info *IsoInfo) IsWindows11() bool {
	var m map[string]json.RawMessage
	if err := json.Unmarshal(info.OsDetect, &m); err != nil {
		return false
	}
	if win, ok := m["Windows"]; ok {
		var w struct {
			IsWin11 bool `json:"is_win11"`
		}
		if err := json.Unmarshal(win, &w); err != nil {
			return false
		}
		return w.IsWin11
	}
	return false
}

func (info *IsoInfo) OsString() string {
	var m map[string]json.RawMessage
	if err := json.Unmarshal(info.OsDetect, &m); err != nil {
		return "Unknown"
	}
	if raw, ok := m["Windows"]; ok {
		var w struct {
			Version *string `json:"version"`
			IsWin11 bool    `json:"is_win11"`
		}
		if err := json.Unmarshal(raw, &w); err != nil {
			return "Windows"
		}
		s := "Windows"
		if w.Version != nil {
			s += " " + *w.Version
		}
		if w.IsWin11 {
			s += " (Win11)"
		}
		return s
	}
	if raw, ok := m["Linux"]; ok {
		var l struct {
			Distro *string `json:"distro"`
		}
		if err := json.Unmarshal(raw, &l); err != nil {
			return "Linux"
		}
		s := "Linux"
		if l.Distro != nil {
			s += " (" + *l.Distro + ")"
		}
		return s
	}
	return "Unknown"
}

type IsoFile struct {
	Path        string `json:"path"`
	Size        uint64 `json:"size"`
	IsDirectory bool   `json:"is_directory"`
	ExtentLBA   uint32 `json:"extent_lba"`
}

type BlockDevice struct {
	Path       string `json:"path"`
	Name       string `json:"name"`
	Size       uint64 `json:"size"`
	Removable  bool   `json:"removable"`
	Model      string `json:"model"`
	Vendor     string `json:"vendor"`
	SectorSize uint32 `json:"sector_size"`
	ReadOnly   bool   `json:"read_only"`
}

func (d *BlockDevice) SizeGB() float64 {
	return float64(d.Size) / (1024 * 1024 * 1024)
}

func (d *BlockDevice) Label() string {
	vendor := trimString(d.Vendor)
	model := trimString(d.Model)
	if vendor != "" && model != "" {
		return vendor + " " + model
	}
	if model != "" {
		return model
	}
	return d.Name
}

func trimString(s string) string {
	result := ""
	for _, c := range s {
		if c != ' ' || (len(result) > 0 && result[len(result)-1] != ' ') {
			result += string(c)
		}
	}
	for len(result) > 0 && result[len(result)-1] == ' ' {
		result = result[:len(result)-1]
	}
	for len(result) > 0 && result[0] == ' ' {
		result = result[1:]
	}
	return result
}

type PartitionPlan struct {
	Scheme        string           `json:"scheme"`
	WriteMode     string           `json:"write_mode"`
	Alignment     uint64           `json:"alignment"`
	NeedsWimSplit bool             `json:"needs_wim_split"`
	Partitions    []PartitionEntry `json:"partitions"`
}

type PartitionEntry struct {
	Label         string      `json:"label"`
	Filesystem    string      `json:"filesystem"`
	PartitionType string      `json:"partition_type"`
	Size          interface{} `json:"size"`
	Bootable      bool        `json:"bootable"`
}

type DriveRisk struct {
	Level    string   `json:"level"`
	Warnings []string `json:"warnings"`
	Blocked  bool     `json:"blocked"`
}

type IsoEntry struct {
	Filename string `json:"filename"`
	Label    string `json:"label"`
	Size     uint64 `json:"size"`
}

type MultiBootPlan struct {
	PartitionPlan PartitionPlan `json:"partition_plan"`
	Isos          []IsoEntry    `json:"isos"`
}

type LanguageEntry struct {
	Language      string `json:"language"`
	LocalizedName string `json:"localized_name"`
}

type ImageFormat int

const (
	FormatRaw ImageFormat = iota
	FormatVhd
	FormatVmdk
	FormatQcow2
	FormatVhdx
)

func (f ImageFormat) String() string {
	switch f {
	case FormatVhd:
		return "vhd"
	case FormatVmdk:
		return "vmdk"
	case FormatQcow2:
		return "qcow2"
	case FormatVhdx:
		return "vhdx"
	default:
		return "raw"
	}
}

func (f ImageFormat) Label() string {
	switch f {
	case FormatVhd:
		return "VHD (Hyper-V)"
	case FormatVmdk:
		return "VMDK (VMware)"
	case FormatQcow2:
		return "QCOW2 (QEMU/Proxmox)"
	case FormatVhdx:
		return "VHDX (Hyper-V Gen2)"
	default:
		return "Raw (.img)"
	}
}

var AllFormats = []ImageFormat{FormatRaw, FormatVhd, FormatVmdk, FormatQcow2, FormatVhdx}
