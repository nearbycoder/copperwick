# Troubleshooting & FAQ

This guide covers the most common issues with installing, launching, and using Copperwick across macOS, Windows, and Linux.

---

## Unsigned-app warnings on first launch

Copperwick's open-source releases are currently **not** signed with a paid Apple Developer ID or Windows Authenticode certificate. Both operating systems show a one-time security warning the first time you open a freshly downloaded build.

### macOS — "Copperwick cannot be opened because the developer cannot be verified" / "Apple could not verify Copperwick"

1. Drag **Copperwick.app** from the `.dmg` into your **Applications** folder first (do not launch it from the mounted disk image).
2. Double-click **Copperwick** in Applications once; click **Done** (or **Cancel**) on the Gatekeeper dialog.
3. Open **System Settings → Privacy & Security**, scroll down to the **Security** section, and click **Open Anyway** next to *"Copperwick was blocked to protect your Mac"*.
4. Confirm with Touch ID or your Mac password, then click **Open**.

*(Terminal alternative if you prefer: `xattr -dr com.apple.quarantine /Applications/Copperwick.app`, then open Copperwick normally.)*

### Windows — "Windows protected your PC" (Microsoft Defender SmartScreen)

1. Double-click `Copperwick-windows-x64-setup.exe` (or `Copperwick.exe` from the portable ZIP).
2. On the SmartScreen dialog, click **More info**.
3. Click **Run anyway**.

You can verify any installer's SHA-256 hash against `SHA256SUMS.txt` on the [Releases page](https://github.com/nearbycoder/copperwick/releases/latest) before opening it.

### Linux — AppImage does not launch when double-clicked

1. Mark the AppImage executable:
   ```sh
   chmod +x Copperwick-linux-x86_64.AppImage
   ./Copperwick-linux-x86_64.AppImage
   ```
2. On Ubuntu 22.04+ / Debian 12+, AppImages require `libfuse2` (or running with `--appimage-extract-and-run`):
   ```sh
   # Option A: install FUSE 2
   sudo apt-get install -y libfuse2

   # Option B: run without FUSE
   ./Copperwick-linux-x86_64.AppImage --appimage-extract-and-run
   ```
   Alternatively, install the `.deb` package (`sudo apt install ./copperwick_amd64.deb`), which does not use FUSE.

---

## Permissions that didn't take

Copperwick asks for **very few permissions** — it never asks for your camera, microphone, screen recording, contacts, or location. The only two optional OS permissions it may request are:

### 1. Notifications (bill reminders & import completion)
- **macOS:** If bill notifications don't appear, open **System Settings → Notifications → Copperwick** and enable **Allow Notifications**. You can also toggle notifications inside Copperwick under **Settings → General → Notifications**.
- **Windows:** Open **Settings → System → Notifications** and ensure notifications are enabled for **Copperwick**.
- **Linux:** Desktop notifications use the standard freedesktop D-Bus notification daemon (built into GNOME, KDE Plasma, XFCE, etc.).

### 2. System Keychain / Credential Store (default ledger key)
- **macOS Keychain:** On first run (without a passphrase), Copperwick stores your random 256-bit database key in your login keychain under `io.github.nearbycoder.Copperwick.ledger`. If macOS prompts for Keychain access after an app update (common with ad-hoc signed builds), click **Always Allow** — or switch to a **Passphrase** in **Settings → Security**, which derives the key via Argon2id and never uses the keychain.
- **Linux Secret Service:** If no keyring daemon (`gnome-keyring` / `kwallet`) is running or unlocked, Copperwick falls back cleanly to a private owner-only key file (`copperwick.key`, mode `0600`) inside your data folder.

### 3. File access (importing statements / exporting CSV & JSON)
- Copperwick uses native OS file pickers and drag-and-drop, so it only reads the specific bank files you select and never asks for Full Disk Access.

---

## Audio and display problems

- **Audio:** Copperwick does not record audio, access your microphone, or play audio. PipeWire/PulseAudio is not required.
- **Blurry text or wrong scaling (HiDPI):**
  - Copperwick uses Rune's native DPI-aware GPU renderer (Metal on macOS, DirectX/Vulkan on Windows, Vulkan on Linux).
  - On **Linux X11**, if fractional scaling looks off, check your desktop's `Xft.dpi` or try running under Wayland.
  - On **Windows**, avoid overriding high-DPI scaling in `Copperwick.exe → Properties → Compatibility`.
- **Blank or flickering window on older graphics drivers:**
  - Update your GPU driver (especially Intel/AMD Mesa on Linux or older integrated graphics on Windows).
  - On Linux, you can test software rendering with Mesa's `lavapipe` driver:
    ```sh
    VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json copperwick
    ```
- **Window feels cramped on a small screen:**
  - The minimum window size is `900×620`. Toggle the sidebar collapsed with the sidebar button in the top-left (or `Cmd+Shift+S` / `Ctrl+Shift+S` where supported) to give tables and charts more horizontal room.

---

## Linux desktop quirks

- **Wayland vs X11:** Copperwick supports both Wayland (with client-side titlebar decorations) and X11. If you hit a Wayland compositor quirk, you can force X11 (via XWayland) by launching with `WAYLAND_DISPLAY= copperwick`.
- **System tray icon missing on GNOME:** Vanilla GNOME removed legacy system-tray icons by default. Install the **AppIndicator and KStatusNotifierItem Support** GNOME extension if you want Copperwick's tray icon in the top bar; Copperwick works normally without it.
- **Missing libraries on minimal Linux distros:** The `.deb` package depends on `libc6 (>= 2.35)`, `libxkbcommon-x11-0`, `libwayland-client0`, and `libfontconfig1`, and recommends `libvulkan1` and `mesa-vulkan-drivers`.
- **Testing status:** Note that Windows and Linux builds are verified automatically in GitHub Actions CI (unit tests, headless UI tests, and headless full-screen renders); real physical Windows/Linux desktop hardware testing is community-driven. Please report desktop-specific quirks via the bug template!

---

## On-device AI & GPU fallback

- **Ask works even without downloading any AI model:** Copperwick's built-in deterministic parser handles common spending, comparison, category, merchant, savings, and date-range questions instantaneously with zero download.
- **Model download interrupted:** Click **Download** again — Copperwick resumes from the `.part` file and verifies the full SHA-256 digest before enabling the model.
- **Checksum mismatch when importing a `.gguf` file:** Only the three pinned Qwen3 GGUF files listed in [docs/USER-GUIDE.md](USER-GUIDE.md#ask-questions-in-plain-english) and [docs/BUILDING.md](BUILDING.md#optional-on-device-ai-models) are accepted. Re-download the exact revision if verification fails.
- **Slow AI responses or GPU crashes:**
  - On **Apple silicon Macs**, `llama.cpp` uses Metal automatically. (Intel Macs run on CPU.)
  - On **Windows & Linux**, release builds include loadable Vulkan + CPU backends: if no Vulkan driver is present, Copperwick automatically falls back to CPU instead of crashing.
  - If your graphics driver has trouble with Vulkan compute shaders, open **Settings → On-device AI**, turn **Use the graphics card** off, and restart Copperwick to force CPU-only inference.
  - If a 4B model uses too much memory, switch to **Qwen3 1.7B (Q8_0)** or **Qwen3 0.6B (Q8_0)** in **Settings → On-device AI**.

---

## Forgotten passphrase or missing ledger key

- **Forgotten passphrase:** Passphrase-protected ledgers derive their AES-256 key on the fly with Argon2id (`64 MiB`, 3 passes). Copperwick **cannot** recover a forgotten passphrase, and there is no backdoor or reset service. If you cannot remember it, you will need to restore from an unencrypted CSV/JSON export or start a new ledger (by moving the old data folder aside).
- **"The ledger key isn't in the system keychain":** This happens if you copied `copperwick.db` to another computer without switching to passphrase mode first, or deleted the keychain item `io.github.nearbycoder.Copperwick.ledger`. To move a ledger cleanly to another computer, first add a temporary passphrase in **Settings → Security**, copy the data folder, unlock on the new computer, and optionally remove the passphrase there.

---

## Bank import quirks

- **Dates look swapped (MM/DD vs DD/MM):** On Step 1 (**Layout**) of the Import Wizard, override the detected date format dropdown; Copperwick saves that mapping for future statements from the same bank.
- **Expenses show up as positive (or income as negative):** Many credit-card CSVs invert signs (charges positive, payments negative). Flip the **Amount sign** option on Step 1 (**Layout**).
- **Duplicate rows not skipped (or skipped unexpectedly):** Copperwick matches duplicates by date, amount, and normalized description (and OFX `FITID` when present). On Step 3 (**Review**), you can manually check or uncheck any individual row before clicking **Import**.
- **My bank's CSV/OFX/QIF format failed to parse:** Open a [bug report](https://github.com/nearbycoder/copperwick/issues/new?template=bug_report.yml) with a **sanitized** 5–10 line sample (replace real names, account numbers, and amounts with fictional values) and we can add it to the `cw-import` fixture corpus.

---

## Logs and filing a bug report

Copperwick writes diagnostics to standard error/output rather than hidden log files. To capture logs when reproducing a bug:

- **macOS:**
  ```sh
  RUST_BACKTRACE=1 /Applications/Copperwick.app/Contents/MacOS/Copperwick
  ```
- **Windows (PowerShell):**
  ```powershell
  $env:RUST_BACKTRACE="1"
  & "$env:LOCALAPPDATA\Programs\Copperwick\Copperwick.exe"
  ```
- **Linux:**
  ```sh
  RUST_BACKTRACE=1 copperwick
  # or for AppImage:
  RUST_BACKTRACE=1 ./Copperwick-linux-x86_64.AppImage
  ```

When opening a [bug report](https://github.com/nearbycoder/copperwick/issues/new?template=bug_report.yml), please include:
1. Your **OS and version** (plus Linux desktop environment & Wayland/X11 if on Linux).
2. **Copperwick version** (check **Settings → About**).
3. **Steps to reproduce** (bonus points if reproducible in sample-data mode).
4. Any **terminal output/backtrace** and **screenshots** (redact real financial numbers or use sample data!).
