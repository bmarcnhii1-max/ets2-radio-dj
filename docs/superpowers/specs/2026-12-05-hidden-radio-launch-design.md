# ETS2 Radio DJ: hidden launch and update release

## Intent
Remove the visible console window caused by the installers starting the radio, and publish a verified update to bmarcnhii1-max/ets2-radio-dj.

## Goals
- Both PowerShell installers start the server directly through pythonw.exe, not cmd.exe or start_radio.bat.
- The Rust launcher retains CREATE_NO_WINDOW and never falls back to console-mode py -3.
- User-facing hints tell people to launch the app, not the BAT file.
- Verify PowerShell, Rust tests and release build; prepare the installer and bundle.
- Integrate verified commits into main and publish a GitHub Release with actual artifacts.

## Non-goals
- Do not delete start_radio.bat; it remains a separate manual entry point.
- Do not alter unrelated or user files, including the existing deletion of _msg.txt.
- Do not fix the unrelated RadioWidget MSBuild issue.

## Constraints
- Preserve existing uncommitted user changes.
- No visible python.exe, cmd.exe or BAT fallback in installer launch.
- Keep server output in server.log and avoid another launch when port 5000 is already responding.
- Publish only binaries built from the verified main commit, with checksums.

## Approaches
1. Fix pythonw startup in both installers, verify the Rust fallback and publish a versioned release. Chosen because it fixes the confirmed window source and delivers an update users can install.
2. Fix only the Rust launcher. Rejected because both PowerShell installers have confirmed cmd.exe invocations.
3. Delete BAT and redesign installation. Rejected as unnecessary: keep BAT as an optional manual entry point.

## Implementation
Add a testable pythonw launch helper to both installers. In Rust, use pythonw directly or py -3w only if the installed Python Launcher confirms support. Update Game Bar and build instructions. Run tests, PowerShell syntax checks, and release build. After verified integration into main, update the project version according to its release convention, build EXE and bundle, verify contents and SHA-256, create the next tag after v1.1.1, and publish the GitHub Release.
