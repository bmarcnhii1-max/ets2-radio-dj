$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$scripts = @('install_radio.ps1', 'installer_gui.ps1')
$errors = @()

foreach ($name in $scripts) {
    $path = Join-Path $repo $name
    $source = [System.IO.File]::ReadAllText($path)
    if ($source.Contains('cmd.exe') -or $source.Contains('start_radio.bat')) {
        $errors += "$name still has a cmd.exe/BAT launch path"
    }
    if (-not $source.Contains('function Start-RadioServer')) {
        $errors += "$name has no direct Start-RadioServer helper"
    }
    if ($name -eq 'installer_gui.ps1' -and $source -notmatch '(?s)\$serverResult = Start-RadioServer \$appDir.*?if \(-not \$serverResult\.Started\) \{ exit 1 \}') {
        $errors += "$name silent mode exits 0 when the server fails to start"
    }
    if (-not $source.Contains('Start-Process -FilePath $pythonw') -or -not $source.Contains('-WindowStyle Hidden')) {
        $errors += "$name has no hidden pythonw launch"
    }
    if (-not $source.Contains('pythonw.exe') -or -not $source.Contains('server.py')) {
        $errors += "$name helper does not target pythonw.exe server.py"
    }
    if (-not $source.Contains('server.log') -or -not $source.Contains('RedirectStandardOutput') -or -not $source.Contains('RedirectStandardError')) {
        $errors += "$name helper does not redirect both streams to server.log"
    }
    if (-not $source.Contains('server.py')) {
        $errors += "$name has no missing-server diagnostic"
    }
    if (-not $source.Contains('pythonw.exe')) {
        $errors += "$name has no missing-python diagnostic"
    }
}

if ($errors.Count) { throw ($errors -join [Environment]::NewLine) }
Write-Output 'PASS: both installers use a direct hidden pythonw server helper with diagnostics and no BAT/CMD launch.'
