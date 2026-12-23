Name:           avvio
Version:        0.1.0
Release:        1%{?dist}
Summary:        Cross-platform bootable USB creator

License:        BlueOak-1.0.0
URL:            https://github.com/ParkWardRR/avvio-boot-creator
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  rust >= 1.75
BuildRequires:  cargo
BuildRequires:  nodejs
BuildRequires:  npm
Recommends:     ntfs-3g
Suggests:       qemu-system-x86-core ovmf

%description
Avvio creates bootable USB drives from ISO, IMG, and RAW images on
Linux and macOS. Features include Windows 11 requirement bypass,
WIM splitting, SIMD-accelerated SHA-256 verification, multi-boot USB
with GRUB and Secure Boot, VM image output (VHD, VMDK, QCOW2, VHDX),
and a web-based TOML config generator.

%prep
%autosetup -n avvio-boot-creator-%{version}

%build
cd crates/avvio-cli/web && npm ci && npm run build && cd ../../..
cargo build --release --locked

%install
install -Dm755 target/release/avvio %{buildroot}%{_bindir}/avvio

%files
%license LICENSE.md
%doc README.md
%{_bindir}/avvio

%changelog
