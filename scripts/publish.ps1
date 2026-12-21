# Publishes TONIQ to a new public GitHub repo and tags v0.1.0,
# which makes GitHub Actions build a downloadable Windows installer.
# Output is also saved to publish-log.txt in the project folder.

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root
$log = Join-Path $root "publish-log.txt"
"TONIQ publish started $(Get-Date)" | Out-File $log -Encoding utf8

function Say($text, $color = "Gray") {
    Write-Host $text -ForegroundColor $color
    $text | Out-File $log -Append -Encoding utf8
}
function Step($text) { Say ""; Say "==> $text" "Green" }
function Run($commandLine) {
    Say "> $commandLine"
    cmd /c "$commandLine 2>&1" | Tee-Object -FilePath $log -Append | Out-Host
    return $LASTEXITCODE
}
$env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")

try {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "GitHub CLI is missing. Run 'Setup TONIQ.cmd' first." }

    Step "Signing in to GitHub"
    cmd /c "gh auth status >nul 2>&1"
    if ($LASTEXITCODE -ne 0) {
        Say "A browser window will open. Sign in and paste the code shown here." "Yellow"
        gh auth login --hostname github.com --git-protocol https --web --scopes workflow
        if ($LASTEXITCODE -ne 0) { throw "GitHub sign-in didn't finish." }
    } else {
        # Pushing the release workflow needs the 'workflow' permission.
        gh auth refresh --hostname github.com --scopes workflow
    }
    gh auth setup-git | Out-Null
    $login = (gh api user --jq .login).Trim()
    $id = (gh api user --jq .id).Trim()
    Say "Signed in as $login"

    Step "Preparing the repo"
    if (-not (Test-Path ".git")) { Run "git init -b main" | Out-Null }
    if (-not (git config user.name)) { git config user.name $login }
    if (-not (git config user.email)) { git config user.email "$id+$login@users.noreply.github.com" }
    New-Item -ItemType Directory -Force -Path ".github\workflows" | Out-Null
    if (Test-Path "docs\release.yml") { Copy-Item "docs\release.yml" ".github\workflows\release.yml" -Force }
    Run "git add -A" | Out-Null
    Run "git commit -m `"TONIQ v0.1.0`"" | Out-Null

    Step "Creating github.com/$login/toniq"
    cmd /c "git remote get-url origin >nul 2>&1"
    if ($LASTEXITCODE -ne 0) {
        if ((Run "gh repo create toniq --public --source . --remote origin --push --description `"TONIQ by CDB Logic: highlight text anywhere on Windows, press a hotkey, get grammar, clarity and tone fixes from Claude.`"") -ne 0) {
            throw "Couldn't create the repo. If 'toniq' already exists on your account, rename or delete it and run this again."
        }
    } else {
        if ((Run "git push -u origin main") -ne 0) { throw "Push failed." }
    }

    Step "Tagging v0.1.0 so GitHub builds the installer"
    Run "git tag -f v0.1.0" | Out-Null
    Run "git push -f origin v0.1.0" | Out-Null

    Say ""
    Say "Published: https://github.com/$login/toniq" "Green"
    Say "The installer builds in about 15 minutes, then shows up as a draft under Releases. Publish the draft to share it."
    "PUBLISH RESULT: SUCCESS https://github.com/$login/toniq" | Out-File $log -Append -Encoding utf8
}
catch {
    Say ""
    Say "Publishing stopped: $_" "Red"
    Say "Tell Claude it stopped. Claude can read publish-log.txt and fix it." "Yellow"
    "PUBLISH RESULT: FAILED" | Out-File $log -Append -Encoding utf8
}
finally {
    Read-Host "Press Enter to close this window"
}
