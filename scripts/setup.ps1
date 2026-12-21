# TONIQ one-click setup.
# Installs the build tools if they're missing, builds TONIQ and starts it.
# Everything it prints is also saved to setup-log.txt in the project folder.

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root
$log = Join-Path $root "setup-log.txt"
"TONIQ setup started $(Get-Date)" | Out-File $log -Encoding utf8

function Say($text, $color = "Gray") {
    Write-Host $text -ForegroundColor $color
    $text | Out-File $log -Append -Encoding utf8
}
function Step($text) { Say ""; Say "==> $text" "Green" }
function Has($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }
function Refresh-Path {
    $env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" +
                [Environment]::GetEnvironmentVariable("Path", "User") + ";" +
                "$env:USERPROFILE\.cargo\bin"
}
# Runs a command, shows its output live and copies it into the log.
function Run($commandLine) {
    Say "> $commandLine"
    cmd /c "$commandLine 2>&1" | Tee-Object -FilePath $log -Append | Out-Host
    return $LASTEXITCODE
}
function Install($id, $extra = "") {
    Say "Installing $id. Click Yes if Windows asks for permission."
    Run "winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements $extra" | Out-Null
}

try {
    Step "Checking winget"
    if (-not (Has winget)) { throw "winget is missing. Install 'App Installer' from the Microsoft Store, then run this again." }

    Refresh-Path

    Step "Node.js"
    if (-not (Has node)) { Install "OpenJS.NodeJS.LTS"; Refresh-Path }
    if (-not (Has node)) { throw "Node.js didn't install." }
    Run "node -v" | Out-Null

    Step "Microsoft C++ Build Tools (the big one, about 10 to 20 minutes the first time)"
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $hasVC = $false
    if (Test-Path $vswhere) {
        $found = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        $hasVC = [bool]$found
    }
    if ($hasVC) { Say "Already installed." }
    else {
        Install "Microsoft.VisualStudio.2022.BuildTools" "--override `"--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended`""
    }

    Step "Rust"
    if (-not (Has cargo)) { Install "Rustlang.Rustup"; Refresh-Path }
    if (-not (Has rustup)) { throw "Rust didn't install." }
    Run "rustup default stable-msvc" | Out-Null
    Run "cargo --version" | Out-Null

    Step "Git and GitHub CLI (for publishing later)"
    if (-not (Has git)) { Install "Git.Git" }
    if (-not (Has gh)) { Install "GitHub.cli" }
    Refresh-Path

    Step "GitHub release workflow"
    New-Item -ItemType Directory -Force -Path ".github\workflows" | Out-Null
    if (Test-Path "docs\release.yml") {
        Copy-Item "docs\release.yml" ".github\workflows\release.yml" -Force
        Say "Placed in .github\workflows\release.yml"
    }

    Step "Installing TONIQ's packages"
    if ((Run "npm install") -ne 0) { throw "npm install failed." }

    Step "Building TONIQ (5 to 10 minutes the first time)"
    if ((Run "npm run tauri build") -ne 0) { throw "The build failed." }

    Step "Starting TONIQ"
    Get-Process toniq -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Process (Join-Path $root "src-tauri\target\release\toniq.exe")
    $installer = Get-ChildItem "src-tauri\target\release\bundle\nsis\*.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    Say ""
    Say "Done. TONIQ is running in your system tray. Settings will open so you can add your API key." "Green"
    if ($installer) { Say "Installer you can share: $($installer.FullName)" }
    "SETUP RESULT: SUCCESS" | Out-File $log -Append -Encoding utf8
}
catch {
    Say ""
    Say "Setup stopped: $_" "Red"
    Say "Tell Claude it stopped. Claude can read setup-log.txt and fix it." "Yellow"
    "SETUP RESULT: FAILED" | Out-File $log -Append -Encoding utf8
}
finally {
    Read-Host "Press Enter to close this window"
}
