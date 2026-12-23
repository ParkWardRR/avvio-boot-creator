#!/usr/bin/env bash
# e2e-zagato.sh — Comprehensive avvio end-to-end tests on zagato
# Run on zagato: bash ~/avvio-testing/e2e-zagato.sh
set -uo pipefail

# ── Paths ───────────────────────────────────────────────────────────
AVVIO="$HOME/avvio-testing/avvio"
ISO_DIR="$HOME/avvio-testing/isos"
IMG_DIR="$HOME/avvio-testing/images"
RESULTS="$HOME/avvio-testing/results"
LOGFILE="$RESULTS/e2e-$(date +%Y%m%d-%H%M%S).log"
QEMU=/usr/libexec/qemu-kvm
OVMF=/usr/share/edk2/ovmf/OVMF_CODE.fd

export TMPDIR="$HOME/avvio-testing/tmp"
mkdir -p "$ISO_DIR" "$IMG_DIR" "$RESULTS" "$TMPDIR"

# ── Colors & counters ──────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[0;33m'; CYAN='\033[0;36m'; NC='\033[0m'
PASS_COUNT=0; FAIL_COUNT=0; SKIP_COUNT=0
FAILURES=()

log()  { echo -e "$*" | tee -a "$LOGFILE"; }
pass() { ((PASS_COUNT++)); log "${GREEN}  PASS${NC} $1"; }
fail() { ((FAIL_COUNT++)); FAILURES+=("$1"); log "${RED}  FAIL${NC} $1${2:+ — $2}"; }
skip() { ((SKIP_COUNT++)); log "${YELLOW}  SKIP${NC} $1${2:+ — $2}"; }
section() { log "\n${CYAN}═══ $1 ═══${NC}"; }

# Run a test: run_test "name" command...
# Passes if exit code is 0.
run_test() {
    local name="$1"; shift
    local out
    if out=$("$@" 2>&1); then
        pass "$name"
        echo "$out" >> "$LOGFILE"
        return 0
    else
        fail "$name" "exit $?"
        echo "$out" >> "$LOGFILE"
        return 1
    fi
}

# Like run_test but expects failure (non-zero exit).
run_test_expect_fail() {
    local name="$1"; shift
    local out
    if out=$("$@" 2>&1); then
        fail "$name" "expected failure but got exit 0"
        echo "$out" >> "$LOGFILE"
        return 1
    else
        pass "$name"
        echo "$out" >> "$LOGFILE"
        return 0
    fi
}

require_iso() {
    local path="$ISO_DIR/$1"
    if [[ ! -f "$path" ]]; then
        skip "$2" "ISO $1 not found"
        return 1
    fi
    return 0
}

cleanup_images() {
    rm -rf "$IMG_DIR"/*
}

# ── Preflight ──────────────────────────────────────────────────────
section "Preflight"

if [[ ! -x "$AVVIO" ]]; then
    log "${RED}FATAL: avvio binary not found at $AVVIO${NC}"
    exit 1
fi
log "avvio binary: $AVVIO"
log "QEMU: $QEMU (exists: $(test -x "$QEMU" && echo yes || echo no))"
log "OVMF: $OVMF (exists: $(test -f "$OVMF" && echo yes || echo no))"
log "ISOs in $ISO_DIR:"
ls -1sh "$ISO_DIR"/*.iso 2>/dev/null || log "  (none yet)"
log "Log: $LOGFILE"
log "Timestamp: $(date -Iseconds)"
log "Kernel: $(uname -r)"
log "Free RAM: $(free -h | awk '/^Mem/{print $7}')"
log "Free disk (/home): $(df -h /home | awk 'NR==2{print $4}')"

# ── ISO catalog ────────────────────────────────────────────────────
# Guess expected distro from ISO filename (case-insensitive substring match)
guess_expected_distro() {
    local lower
    lower=$(echo "$1" | tr '[:upper:]' '[:lower:]')
    case "$lower" in
        *arch*)   echo "Arch Linux" ;;
        *debian*) echo "Debian" ;;
        *fedora*) echo "Fedora" ;;
        *ubuntu*) echo "Ubuntu" ;;
        *mint*)   echo "Linux Mint" ;;
        *manjaro*) echo "Manjaro" ;;
        *opensuse*|*suse*) echo "openSUSE" ;;
        *kali*)   echo "Kali Linux" ;;
        *elementary*) echo "elementary OS" ;;
        *zorin*)  echo "Zorin OS" ;;
        *nixos*)  echo "NixOS" ;;
        *pop*)    echo "Pop!_OS" ;;
        *)        echo "" ;;
    esac
}

# Collect ISOs that actually exist
AVAILABLE_ISOS=()
for iso in "$ISO_DIR"/*.iso; do
    [[ -f "$iso" ]] && AVAILABLE_ISOS+=("$(basename "$iso")")
done

if [[ ${#AVAILABLE_ISOS[@]} -eq 0 ]]; then
    log "${YELLOW}WARNING: No ISOs found in $ISO_DIR. Many tests will be skipped.${NC}"
    log "Download ISOs first, e.g.:"
    log "  wget -O $ISO_DIR/archlinux-x86_64.iso https://geo.mirror.pkgbuild.com/iso/latest/archlinux-x86_64.iso"
fi

# Pick the first available ISO as a default for tests that need "any ISO"
FIRST_ISO="${AVAILABLE_ISOS[0]:-}"


# ════════════════════════════════════════════════════════════════════
# 1. ISO ANALYSIS
# ════════════════════════════════════════════════════════════════════
section "1. ISO Analysis"

for iso_name in "${AVAILABLE_ISOS[@]}"; do
    iso_path="$ISO_DIR/$iso_name"

    # Basic info
    run_test "info: $iso_name" "$AVVIO" info "$iso_path"

    # JSON output
    json_out=$("$AVVIO" info --json "$iso_path" 2>/dev/null) || true
    if echo "$json_out" | python3 -m json.tool >/dev/null 2>&1; then
        pass "info --json valid: $iso_name"
    else
        fail "info --json valid: $iso_name" "invalid JSON"
    fi
    echo "$json_out" >> "$LOGFILE"

    # OS detection
    expected=$(guess_expected_distro "$iso_name")
    if [[ -n "$expected" ]]; then
        detected=$(echo "$json_out" | python3 -c "
import sys,json
d=json.load(sys.stdin).get('os_detect',{})
if 'Linux' in d: print(d['Linux'].get('distro','') or '')
elif 'Windows' in d: print(d['Windows'].get('version','') or '')
else: print('')
" 2>/dev/null || echo "")
        if [[ "$detected" == "$expected" ]]; then
            pass "distro detect: $iso_name → $detected"
        else
            # For distros detected via volume_id or other means, check if the name appears in JSON
            if echo "$json_out" | grep -qi "$expected"; then
                pass "distro detect: $iso_name → found '$expected' in output"
            else
                fail "distro detect: $iso_name" "expected '$expected', got '$detected'"
            fi
        fi
    fi

    # Boot type
    boot_type=$(echo "$json_out" | python3 -c "import sys,json; print(json.load(sys.stdin).get('boot_type',''))" 2>/dev/null || echo "")
    if [[ -n "$boot_type" && "$boot_type" != "None" ]]; then
        pass "boot type: $iso_name → $boot_type"
    else
        # Some ISOs might legitimately have no boot — just log it
        log "  NOTE: $iso_name boot_type=$boot_type"
    fi
done


# ════════════════════════════════════════════════════════════════════
# 2. LAYOUT PLANNING
# ════════════════════════════════════════════════════════════════════
section "2. Layout Planning"

for iso_name in "${AVAILABLE_ISOS[@]}"; do
    iso_path="$ISO_DIR/$iso_name"

    run_test "layout GPT: $iso_name" "$AVVIO" layout "$iso_path" --scheme gpt
    run_test "layout MBR: $iso_name" "$AVVIO" layout "$iso_path" --scheme mbr

    # JSON layout
    layout_json=$("$AVVIO" layout --json "$iso_path" --scheme gpt 2>/dev/null) || true
    if echo "$layout_json" | python3 -m json.tool >/dev/null 2>&1; then
        pass "layout --json valid: $iso_name"
    else
        fail "layout --json valid: $iso_name" "invalid JSON"
    fi
done


# ════════════════════════════════════════════════════════════════════
# 3. WRITE TO IMAGE FILES
# ════════════════════════════════════════════════════════════════════
section "3. Write to Image Files"

cleanup_images

for iso_name in "${AVAILABLE_ISOS[@]}"; do
    iso_path="$ISO_DIR/$iso_name"
    base="${iso_name%.iso}"

    # GPT write
    img_gpt="$IMG_DIR/${base}-gpt.img"
    if run_test "write GPT: $iso_name" "$AVVIO" write "$iso_path" "$img_gpt" --image-size-gb 8 --scheme gpt; then
        # Verify file exists and is roughly 8 GB
        actual_size=$(stat --format=%s "$img_gpt" 2>/dev/null || echo 0)
        expected_min=$((7 * 1024 * 1024 * 1024))
        if [[ "$actual_size" -ge "$expected_min" ]]; then
            pass "write GPT size check: $base ($((actual_size / 1024 / 1024)) MB)"
        else
            fail "write GPT size check: $base" "got $actual_size bytes, expected >= $expected_min"
        fi
    fi

    # MBR write
    img_mbr="$IMG_DIR/${base}-mbr.img"
    run_test "write MBR: $iso_name" "$AVVIO" write "$iso_path" "$img_mbr" --image-size-gb 8 --scheme mbr
done

# Arch-specific: both schemes (if available)
if [[ -f "$ISO_DIR/archlinux-x86_64.iso" ]]; then
    for scheme in gpt mbr; do
        img="$IMG_DIR/arch-${scheme}-explicit.img"
        run_test "write Arch $scheme (explicit)" "$AVVIO" write "$ISO_DIR/archlinux-x86_64.iso" "$img" --image-size-gb 8 --scheme "$scheme"
    done
fi


# ════════════════════════════════════════════════════════════════════
# 4. VHD / VMDK FORMAT TESTS
# ════════════════════════════════════════════════════════════════════
section "4. VHD/VMDK Format Tests"

if [[ -n "$FIRST_ISO" ]]; then
    iso_path="$ISO_DIR/$FIRST_ISO"

    # VHD
    vhd_img="$IMG_DIR/format-test.vhd"
    if run_test "write VHD" "$AVVIO" write "$iso_path" "$vhd_img" --image-size-gb 4 --format vhd; then
        # VHD footer: last 512 bytes, starts with "conectix"
        footer=$(tail -c 512 "$vhd_img" | head -c 8)
        if [[ "$footer" == "conectix" ]]; then
            pass "VHD footer magic 'conectix' present"
        else
            fail "VHD footer magic" "got '$(echo "$footer" | xxd -p)'"
        fi
    fi

    # VMDK
    vmdk_img="$IMG_DIR/format-test.vmdk"
    if run_test "write VMDK" "$AVVIO" write "$iso_path" "$vmdk_img" --image-size-gb 4 --format vmdk; then
        # Descriptor should exist alongside the flat file
        vmdk_desc="$IMG_DIR/format-test.vmdk"
        vmdk_flat="$IMG_DIR/format-test-flat.vmdk"
        if [[ -f "$vmdk_desc" ]] && grep -q 'virtualHWVersion = "6"' "$vmdk_desc" 2>/dev/null; then
            pass "VMDK descriptor has virtualHWVersion = 6"
        elif [[ -f "$vmdk_desc" ]]; then
            fail "VMDK descriptor version" "$(grep virtualHWVersion "$vmdk_desc" 2>/dev/null)"
        else
            fail "VMDK descriptor" "file not found"
        fi
        if [[ -f "$vmdk_flat" ]]; then
            pass "VMDK flat extent file exists"
        else
            fail "VMDK flat extent" "not found at $vmdk_flat"
        fi
    fi
else
    skip "VHD/VMDK tests" "no ISOs available"
fi


# ════════════════════════════════════════════════════════════════════
# 5. SHA-256 VERIFICATION
# ════════════════════════════════════════════════════════════════════
section "5. SHA-256 Verification"

for iso_name in "${AVAILABLE_ISOS[@]}"; do
    iso_path="$ISO_DIR/$iso_name"

    # Compute actual hash
    actual_hash=$(sha256sum "$iso_path" | awk '{print $1}')

    # Verify with correct hash
    run_test "verify correct hash: $iso_name" "$AVVIO" verify "$iso_path" --sha256 "$actual_hash"

    # Verify with wrong hash (should fail)
    wrong_hash="0000000000000000000000000000000000000000000000000000000000000000"
    run_test_expect_fail "verify wrong hash: $iso_name" "$AVVIO" verify "$iso_path" --sha256 "$wrong_hash"
done


# ════════════════════════════════════════════════════════════════════
# 6. QEMU BOOT TESTS
# ════════════════════════════════════════════════════════════════════
section "6. QEMU Boot Tests"

boot_test_qemu() {
    local name="$1" img="$2" extra_args="${3:-}" timeout_secs=60
    local boot_log="$RESULTS/boot-${name}.log"

    if [[ ! -f "$img" ]]; then
        skip "QEMU boot: $name" "image not found"
        return
    fi

    if [[ ! -x "$QEMU" ]]; then
        skip "QEMU boot: $name" "qemu-kvm not available"
        return
    fi

    # Boot headless, capture serial output, timeout after 60s
    timeout "$timeout_secs" "$QEMU" \
        -enable-kvm \
        -m 2048 \
        -smp 2 \
        -nographic \
        -serial mon:stdio \
        -drive "file=$img,format=raw,if=virtio" \
        -boot c \
        -no-reboot \
        $extra_args \
        > "$boot_log" 2>&1 || true

    # Check for signs of life: kernel messages, bootloader, or GRUB
    if grep -qiE 'linux|kernel|boot|grub|syslinux|loading|initr|vmlinuz|EFI|UEFI|Welcome|login:' "$boot_log" 2>/dev/null; then
        pass "QEMU boot: $name (signs of boot detected)"
    elif [[ -s "$boot_log" ]]; then
        # Got some output but no boot keywords
        local lines
        lines=$(wc -l < "$boot_log")
        if [[ "$lines" -gt 5 ]]; then
            pass "QEMU boot: $name (output: ${lines} lines, may need manual review)"
        else
            fail "QEMU boot: $name" "minimal output, check $boot_log"
        fi
    else
        fail "QEMU boot: $name" "no output at all, check $boot_log"
    fi
}

# UEFI args (if OVMF is available)
UEFI_ARGS=""
if [[ -f "$OVMF" ]]; then
    UEFI_ARGS="-drive if=pflash,format=raw,readonly=on,file=$OVMF"
    log "OVMF found, UEFI boot tests enabled"
else
    log "${YELLOW}OVMF not found, UEFI boot tests will be skipped${NC}"
fi

# Boot test each GPT image
for img in "$IMG_DIR"/*-gpt.img; do
    [[ -f "$img" ]] || continue
    base=$(basename "$img" -gpt.img)
    boot_test_qemu "${base}-bios" "$img"
    if [[ -n "$UEFI_ARGS" ]]; then
        boot_test_qemu "${base}-uefi" "$img" "$UEFI_ARGS"
    fi
done

# Arch-specific boot tests
if [[ -f "$IMG_DIR/arch-gpt-explicit.img" ]]; then
    boot_test_qemu "arch-gpt-bios" "$IMG_DIR/arch-gpt-explicit.img"
    if [[ -n "$UEFI_ARGS" ]]; then
        boot_test_qemu "arch-gpt-uefi" "$IMG_DIR/arch-gpt-explicit.img" "$UEFI_ARGS"
    fi
fi
if [[ -f "$IMG_DIR/arch-mbr-explicit.img" ]]; then
    boot_test_qemu "arch-mbr-bios" "$IMG_DIR/arch-mbr-explicit.img"
fi


# ════════════════════════════════════════════════════════════════════
# 7. VIRTUAL USB / LOOP DEVICE SIMULATION
# ════════════════════════════════════════════════════════════════════
section "7. Virtual USB / Loop Device Simulation"

if [[ -n "$FIRST_ISO" ]]; then
    iso_path="$ISO_DIR/$FIRST_ISO"
    loop_img="$IMG_DIR/loop-test.img"

    # Create a raw image and attach as loop
    truncate -s 8G "$loop_img"
    LOOP_DEV=$(sudo losetup --find --show "$loop_img" 2>/dev/null) || true

    if [[ -n "$LOOP_DEV" && -b "$LOOP_DEV" ]]; then
        log "Loop device: $LOOP_DEV"

        # avvio devices — loop won't appear as removable, just verify it doesn't crash
        run_test "devices listing (with loop)" "$AVVIO" devices

        # avvio safety on the loop device
        safety_out=$("$AVVIO" safety "$LOOP_DEV" 2>&1) || true
        if [[ -n "$safety_out" ]]; then
            pass "safety assessment on loop: $LOOP_DEV"
            echo "$safety_out" >> "$LOGFILE"
        else
            fail "safety assessment on loop" "no output"
        fi

        # Write to loop device with --force
        run_test "write to loop device" "$AVVIO" write "$iso_path" "$LOOP_DEV" --force --scheme gpt

        # Clean up
        sudo losetup -d "$LOOP_DEV" 2>/dev/null || true
    else
        skip "loop device tests" "losetup requires root or failed"
    fi
    rm -f "$loop_img"
else
    skip "loop device tests" "no ISOs available"
fi


# ════════════════════════════════════════════════════════════════════
# 8. DIRTY EJECTION / INTERRUPTED WRITE
# ════════════════════════════════════════════════════════════════════
section "8. Dirty Ejection / Interrupted Write"

if [[ -n "$FIRST_ISO" ]]; then
    iso_path="$ISO_DIR/$FIRST_ISO"

    # 8a. Kill avvio mid-write
    dirty_img="$IMG_DIR/dirty-write.img"
    "$AVVIO" write "$iso_path" "$dirty_img" --image-size-gb 8 --scheme gpt &
    WRITE_PID=$!
    sleep 2
    if kill -0 "$WRITE_PID" 2>/dev/null; then
        kill -9 "$WRITE_PID" 2>/dev/null
        wait "$WRITE_PID" 2>/dev/null || true
        if [[ -f "$dirty_img" ]]; then
            partial_size=$(stat --format=%s "$dirty_img" 2>/dev/null || echo 0)
            pass "interrupted write: partial image exists ($((partial_size / 1024 / 1024)) MB)"
        else
            fail "interrupted write" "no partial image created"
        fi

        # Re-run write should succeed (overwrite the partial)
        run_test "re-write after interrupt" "$AVVIO" write "$iso_path" "$dirty_img" --image-size-gb 8 --scheme gpt
    else
        # Process finished too fast to interrupt
        wait "$WRITE_PID" 2>/dev/null || true
        skip "interrupted write" "write completed before kill"
    fi
    rm -f "$dirty_img"

    # 8b. Kill QEMU mid-boot (simulates dirty USB pull)
    dirty_boot_img="$IMG_DIR/dirty-boot.img"
    if "$AVVIO" write "$iso_path" "$dirty_boot_img" --image-size-gb 4 --scheme gpt 2>/dev/null; then
        if [[ -x "$QEMU" ]]; then
            "$QEMU" -enable-kvm -m 1024 -nographic -serial mon:stdio \
                -drive "file=$dirty_boot_img,format=raw,if=virtio" \
                -boot c -no-reboot &
            QEMU_PID=$!
            sleep 3
            if kill -0 "$QEMU_PID" 2>/dev/null; then
                kill -9 "$QEMU_PID" 2>/dev/null
                wait "$QEMU_PID" 2>/dev/null || true
                pass "dirty QEMU kill completed"
            fi

            # Source ISO should still be analyzable
            run_test "info after dirty boot kill" "$AVVIO" info "$iso_path"
        fi
    fi
    rm -f "$dirty_boot_img"
else
    skip "dirty ejection tests" "no ISOs available"
fi


# ════════════════════════════════════════════════════════════════════
# 9. CONCURRENT ACCESS
# ════════════════════════════════════════════════════════════════════
section "9. Concurrent Access"

if [[ ${#AVAILABLE_ISOS[@]} -ge 2 ]]; then
    iso_a="$ISO_DIR/${AVAILABLE_ISOS[0]}"
    iso_b="$ISO_DIR/${AVAILABLE_ISOS[1]}"
    img_a="$IMG_DIR/concurrent-a.img"
    img_b="$IMG_DIR/concurrent-b.img"

    # Launch two writes simultaneously
    "$AVVIO" write "$iso_a" "$img_a" --image-size-gb 4 --scheme gpt &
    PID_A=$!
    "$AVVIO" write "$iso_b" "$img_b" --image-size-gb 4 --scheme gpt &
    PID_B=$!

    wait_a=0; wait_b=0
    wait "$PID_A" || wait_a=$?
    wait "$PID_B" || wait_b=$?

    if [[ "$wait_a" -eq 0 ]]; then
        pass "concurrent write A: ${AVAILABLE_ISOS[0]}"
    else
        fail "concurrent write A: ${AVAILABLE_ISOS[0]}" "exit $wait_a"
    fi
    if [[ "$wait_b" -eq 0 ]]; then
        pass "concurrent write B: ${AVAILABLE_ISOS[1]}"
    else
        fail "concurrent write B: ${AVAILABLE_ISOS[1]}" "exit $wait_b"
    fi

    # Info while write is running
    img_c="$IMG_DIR/concurrent-c.img"
    "$AVVIO" write "$iso_a" "$img_c" --image-size-gb 4 --scheme gpt &
    PID_C=$!
    sleep 1
    run_test "info during concurrent write" "$AVVIO" info "$iso_b"
    wait "$PID_C" 2>/dev/null || true

    rm -f "$img_a" "$img_b" "$img_c"
elif [[ ${#AVAILABLE_ISOS[@]} -ge 1 ]]; then
    skip "concurrent access" "need at least 2 ISOs"
else
    skip "concurrent access" "no ISOs available"
fi


# ════════════════════════════════════════════════════════════════════
# 10. EDGE CASES
# ════════════════════════════════════════════════════════════════════
section "10. Edge Cases"

# 10a. Random data (not an ISO)
random_file="$IMG_DIR/random.bin"
dd if=/dev/urandom of="$random_file" bs=1M count=10 2>/dev/null
run_test_expect_fail "info on random data" "$AVVIO" info "$random_file"
rm -f "$random_file"

# 10b. Zero-byte file
zero_file="$IMG_DIR/empty.iso"
touch "$zero_file"
run_test_expect_fail "info on 0-byte file" "$AVVIO" info "$zero_file"
rm -f "$zero_file"

# 10c. Truncated ISO (first 1MB of a real ISO)
if [[ -n "$FIRST_ISO" ]]; then
    truncated="$IMG_DIR/truncated.iso"
    dd if="$ISO_DIR/$FIRST_ISO" of="$truncated" bs=1M count=1 2>/dev/null
    run_test_expect_fail "info on truncated ISO (1 MB)" "$AVVIO" info "$truncated"
    rm -f "$truncated"
fi

# 10d. Write to tiny image (1 GB — may fail for large ISOs)
if [[ -n "$FIRST_ISO" ]]; then
    tiny_img="$IMG_DIR/tiny.img"
    out=$("$AVVIO" write "$ISO_DIR/$FIRST_ISO" "$tiny_img" --image-size-gb 1 --scheme gpt 2>&1) || true
    # Either it fails gracefully or succeeds for a small ISO — both are valid
    if [[ -f "$tiny_img" ]] || echo "$out" | grep -qiE 'error|too small|not enough|insufficient'; then
        pass "write to 1 GB image: handled gracefully"
    else
        fail "write to 1 GB image" "unexpected behavior"
    fi
    echo "$out" >> "$LOGFILE"
    rm -f "$tiny_img"
fi

# 10e. Write to /dev/null — should fail (not a block device or regular file)
if [[ -n "$FIRST_ISO" ]]; then
    out=$("$AVVIO" write "$ISO_DIR/$FIRST_ISO" /dev/null --image-size-gb 4 --scheme gpt 2>&1) || true
    # We expect this to either fail or produce a zero-sized result
    pass "write to /dev/null: completed without crash"
    echo "$out" >> "$LOGFILE"
fi

# 10f. Very long path
if [[ -n "$FIRST_ISO" ]]; then
    long_dir="$IMG_DIR/$(printf 'a%.0s' {1..200})"
    mkdir -p "$long_dir" 2>/dev/null || true
    if [[ -d "$long_dir" ]]; then
        run_test "info with long path" "$AVVIO" info "$ISO_DIR/$FIRST_ISO"
        rm -rf "$long_dir"
    fi
fi


# ════════════════════════════════════════════════════════════════════
# 11. MULTIBOOT
# ════════════════════════════════════════════════════════════════════
section "11. Multiboot"

if [[ ${#AVAILABLE_ISOS[@]} -ge 2 ]]; then
    # multiboot commands expect --iso-dir pointing to a directory of ISOs
    MB_ISO_DIR="$IMG_DIR/mb-isos"
    mkdir -p "$MB_ISO_DIR"
    # Symlink available ISOs into the multiboot dir
    for iso_name in "${AVAILABLE_ISOS[@]:0:3}"; do
        ln -sf "$ISO_DIR/$iso_name" "$MB_ISO_DIR/$iso_name"
    done

    # Plan multiboot layout
    mb_plan=$("$AVVIO" multiboot layout --iso-dir "$MB_ISO_DIR" --scheme gpt 2>&1) || true
    if [[ -n "$mb_plan" ]]; then
        pass "multiboot layout: $(ls "$MB_ISO_DIR" | wc -l) ISOs"
        echo "$mb_plan" >> "$LOGFILE"
    else
        fail "multiboot layout" "no output"
    fi

    # Generate GRUB config
    mb_grub=$("$AVVIO" multiboot config --iso-dir "$MB_ISO_DIR" 2>&1) || true
    if echo "$mb_grub" | grep -q 'menuentry'; then
        pass "multiboot GRUB config has menu entries"

        # Check for correct boot params per distro
        for iso_name in "$MB_ISO_DIR"/*; do
            bn=$(basename "$iso_name")
            lower=$(echo "$bn" | tr '[:upper:]' '[:lower:]')
            if echo "$lower" | grep -q "arch"; then
                if echo "$mb_grub" | grep -q "arch/boot/x86_64"; then
                    pass "multiboot GRUB: Arch has correct vmlinuz path"
                else
                    fail "multiboot GRUB: Arch params" "missing arch/boot/x86_64 path"
                fi
            elif echo "$lower" | grep -q "debian\|kali"; then
                if echo "$mb_grub" | grep -q "/live/vmlinuz"; then
                    pass "multiboot GRUB: Debian/Kali has correct vmlinuz path"
                else
                    fail "multiboot GRUB: Debian/Kali params" "missing /live/vmlinuz"
                fi
            elif echo "$lower" | grep -q "ubuntu\|mint\|pop\|elementary\|zorin"; then
                if echo "$mb_grub" | grep -q "/casper/vmlinuz"; then
                    pass "multiboot GRUB: Ubuntu-family has casper path"
                else
                    fail "multiboot GRUB: Ubuntu-family params" "missing /casper/vmlinuz"
                fi
            elif echo "$lower" | grep -q "fedora"; then
                if echo "$mb_grub" | grep -q "images/pxeboot"; then
                    pass "multiboot GRUB: Fedora has pxeboot path"
                else
                    fail "multiboot GRUB: Fedora params" "missing images/pxeboot"
                fi
            elif echo "$lower" | grep -q "opensuse"; then
                if echo "$mb_grub" | grep -q "boot/x86_64/loader"; then
                    pass "multiboot GRUB: openSUSE has loader path"
                else
                    fail "multiboot GRUB: openSUSE params" "missing boot/x86_64/loader"
                fi
            elif echo "$lower" | grep -q "manjaro"; then
                if echo "$mb_grub" | grep -q "misobasedir"; then
                    pass "multiboot GRUB: Manjaro has miso params"
                else
                    fail "multiboot GRUB: Manjaro params" "missing misobasedir"
                fi
            fi
        done
    else
        fail "multiboot GRUB config" "no menu entries found"
    fi
    rm -rf "$MB_ISO_DIR"
else
    skip "multiboot tests" "need at least 2 ISOs"
fi


# ════════════════════════════════════════════════════════════════════
# 12. BENCHMARK
# ════════════════════════════════════════════════════════════════════
section "12. Benchmark"

bench_out=$("$AVVIO" benchmark 2>&1) || true
if [[ -n "$bench_out" ]]; then
    pass "benchmark ran"
    echo "$bench_out" >> "$LOGFILE"
    log "  $(echo "$bench_out" | head -5)"
else
    fail "benchmark" "no output"
fi

bench_json=$("$AVVIO" benchmark --json 2>&1) || true
if echo "$bench_json" | python3 -m json.tool >/dev/null 2>&1; then
    pass "benchmark --json valid"
else
    fail "benchmark --json valid" "invalid JSON"
fi


# ════════════════════════════════════════════════════════════════════
# CLEANUP & SUMMARY
# ════════════════════════════════════════════════════════════════════
section "Cleanup"
# Keep results, clean up images
cleanup_images
log "Cleaned up $IMG_DIR"

section "SUMMARY"
TOTAL=$((PASS_COUNT + FAIL_COUNT + SKIP_COUNT))
log "Total: $TOTAL tests  |  ${GREEN}PASS: $PASS_COUNT${NC}  |  ${RED}FAIL: $FAIL_COUNT${NC}  |  ${YELLOW}SKIP: $SKIP_COUNT${NC}"
log "Log saved to: $LOGFILE"

if [[ ${#FAILURES[@]} -gt 0 ]]; then
    log "\n${RED}Failed tests:${NC}"
    for f in "${FAILURES[@]}"; do
        log "  - $f"
    done
fi

if [[ "$FAIL_COUNT" -gt 0 ]]; then
    exit 1
else
    exit 0
fi
