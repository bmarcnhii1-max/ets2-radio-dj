# ETS2 Radio DJ: hidden launch and update release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (- [ ]) syntax for tracking.

**Goal:** Installers start the server without a CMD window, and a verified application build ships in a new GitHub Release with installable files.

**Architecture:** PowerShell installers call pythonw.exe directly and log output. The Rust launcher uses a console-free Python path. Verified commits are integrated into main, then built and published from main.

**Tech Stack:** PowerShell, Rust/Cargo, Python bundle builder, GitHub CLI.

**Spec:** docs/superpowers/specs/2026-12-05-hidden-radio-launch-design.md

## Global Constraints
- Never use cmd.exe or start_radio.bat in the installer launch path.
- Never run python.exe with a visible console as a fallback.
- Do not alter or restore the user deletion of _msg.txt.
- Keep diagnostic server output in server.log.
- Do not publish artifacts not built from the verified main commit.

## Review Focus
- Python or pythonw is missing: installer reports a clear warning without opening CMD.
- App path contains spaces: server.py is passed as one correctly quoted argument.
- Port 5000 is occupied: installer does not launch a second server.
- Server exits with an error: stderr remains in server.log.
- Build or packaging fails: cancel publication and leave the existing release unchanged.

---

### Task 1: Direct hidden launch from installers

**Files:** install_radio.ps1, installer_gui.ps1, tests/test_hidden_radio_launch.ps1

**Interfaces:** Both installers call equivalent helper behavior that accepts the app directory and clearly reports missing server.py or pythonw.exe.

- [ ] Write checks for no cmd.exe/BAT launch paths in either installer and a direct pythonw helper.
- [ ] Run pwsh -NoProfile -File tests/test_hidden_radio_launch.ps1; confirm expected RED on the existing CMD calls.
- [ ] Implement pythonw.exe server.py with -WorkingDirectory, hidden window, stdout/stderr redirected to server.log, and a port 5000 check before launch.
- [ ] Use the helper in every GUI/silent install path; if pythonw is missing, warn and do not fall back to visible execution.
- [ ] Run the PowerShell regression test and parser for both scripts; expect PASS and zero parse errors.

### Task 2: Rust launcher and user hints

**Files:** installer-rust/src/proc.rs, RadioWidget/RadioWidget.xaml.cs, build_widget.ps1

**Interfaces:** Preserve public signatures pythonw() -> Option<(String, Vec<String>)> and spawn_server(app_dir: &Path) -> Result<(), String>.

- [ ] Add a unit test proving the fallback never returns console-mode py -3.
- [ ] Run cargo test --manifest-path installer-rust/Cargo.toml and confirm expected failure for fallback behavior.
- [ ] Change fallback to py -3w only if the installed launcher confirms support; otherwise return no interpreter. Preserve CREATE_NO_WINDOW.
- [ ] Replace the start_radio.bat instruction with launching the app; do not modify the BAT itself.
- [ ] Run Rust tests, PowerShell parsing and a search for the obsolete launch chain in installers and hints.

### Task 3: Verified release build

**Files:** installer-rust/Cargo.toml, release metadata if required by the existing process, release EXE and ETS2RadioDJ_bundle.zip.

- [ ] Inspect latest tag, README and existing GitHub Release assets to determine the next tag and exact replacement asset names.
- [ ] Run cargo test --manifest-path installer-rust/Cargo.toml and cargo build --release --manifest-path installer-rust/Cargo.toml.
- [ ] Rebuild the bundle; verify ZIP listing, required files, size and SHA-256 of every release binary.
- [ ] Prepare release notes with changes, upgrade steps and exact checksums.

### Task 4: Integrate into main and publish

**Files:** Only verified changes from Tasks 1-3; exclude the deletion of _msg.txt.

- [ ] Inspect git diff, worktree status and commit contents; preserve the user deletion outside the release integration.
- [ ] Integrate the verified fix into main without force push; use the existing main worktree only after verifying it is clean and synchronized.
- [ ] Rerun the full tests and build from the merged main commit.
- [ ] Create the next versioned GitHub Release with fresh EXE/ZIP and SHA-256; do not alter the previous release.
- [ ] Verify release page, tag target commit and downloadable assets with API/CLI.
