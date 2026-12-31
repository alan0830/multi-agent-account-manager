# Disposable hosted CI only: never run this script against a real user profile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$HashFile,
    [Parameter(Mandatory)][ValidateSet('currentUser', 'allUsers')][string]$Scope,
    [Parameter(Mandatory)][string]$ExpectedVersion,
    [Parameter(Mandatory)][string]$EvidencePath,
    [switch]$LegacyCurrentUser,
    [string]$PreviousInstaller,
    [string]$PreviousHashFile
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'alan0830/multi-agent-account-manager') {
    throw 'This mutating smoke test is restricted to the disposable GitHub-hosted Windows runner in the fork.'
}
if ($LegacyCurrentUser -and $Scope -ne 'currentUser') { throw 'The released 1.1.1 package supports current-user only.' }
if ($PreviousInstaller -and ($Scope -ne 'currentUser' -or -not $PreviousHashFile -or ($LegacyCurrentUser -and $ExpectedVersion -ne '1.1.1'))) { throw 'Upgrade fixture is restricted to current-user stable 1.1.0 -> 1.1.1 or stable 1.1.1 -> candidate.' }

$evidence = [ordered]@{
    commit = $env:GITHUB_SHA
    run = $env:GITHUB_RUN_ID
    scope = $Scope
    expectedVersion = $ExpectedVersion
    environment = 'GitHub-hosted Windows CI; not interactive Windows 11 VM'
    legacyCurrentUser = [bool]$LegacyCurrentUser
    upgradeFixture = [bool]$PreviousInstaller
    checks = [ordered]@{}
    completed = $false
}
function Save-SmokeEvidence {
    $parent = Split-Path -Parent $EvidencePath
    if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    $tmpEvidence = "$EvidencePath.tmp"
    $evidence | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $tmpEvidence -Encoding utf8NoBOM
    Move-Item -LiteralPath $tmpEvidence -Destination $EvidencePath -Force
}
function Assert-Check([string]$Name, [bool]$Passed) {
    $evidence.checks[$Name] = $Passed
    Write-Host "$Name = $Passed"
    Save-SmokeEvidence
    if (-not $Passed) { throw "Smoke assertion failed: $Name" }
}
function Wait-Condition([scriptblock]$Condition, [int]$Seconds) {
    $until = (Get-Date).AddSeconds($Seconds)
    do {
        if (& $Condition) { return $true }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $until)
    return $false
}
function Start-DirectChild([string]$Path, [string[]]$Arguments = @()) {
    # Do not use ShellExecute or RunAs: an elevation prompt can block before
    # Start-Process returns on an unattended hosted runner. A missing elevated
    # token is an explicit failed prerequisite, never an auto-elevation bypass.
    $psi = [System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = (Resolve-Path -LiteralPath $Path).Path
    $psi.WorkingDirectory = [IO.Path]::GetDirectoryName($psi.FileName)
    $psi.UseShellExecute = $false
    foreach ($argument in $Arguments) { [void]$psi.ArgumentList.Add($argument) }
    $evidence.lastPhase = 'starting ' + [IO.Path]::GetFileName($Path)
    Write-Host $evidence.lastPhase
    Save-SmokeEvidence
    $proc = [System.Diagnostics.Process]::Start($psi)
    if ($null -eq $proc) { throw 'Direct process start returned no child.' }
    $evidence.lastPhase = 'started ' + [IO.Path]::GetFileName($Path)
    Write-Host "$($evidence.lastPhase); PID $($proc.Id)"
    Save-SmokeEvidence
    return $proc
}
function Start-Bounded([string]$Path, [string[]]$Arguments, [int]$Seconds) {
    $proc = Start-DirectChild $Path $Arguments
    try {
        if (-not $proc.WaitForExit($Seconds * 1000)) {
            try { $proc.Kill($true) } catch { Write-Warning 'Could not stop the disposable process tree.' }
            throw "Installer or uninstaller timed out after $Seconds seconds."
        }
        Write-Host "Child exited with code $($proc.ExitCode)"
        return $proc.ExitCode
    } finally {
        $proc.Dispose()
    }
}
function Get-UninstallRecords([string]$RegistryRoot) {
    @(
        "$RegistryRoot\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\MAAM Taiwan",
        "$RegistryRoot\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\MAAM Taiwan"
    ) | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Get-ItemProperty -LiteralPath $_ }
}
function Find-Shortcuts([string]$Folder, [string]$Target) {
    if (-not (Test-Path -LiteralPath $Folder)) { return @() }
    $shell = New-Object -ComObject WScript.Shell
    return @(Get-ChildItem -Path $Folder -Filter 'MAAM Taiwan.lnk' -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $shell.CreateShortcut($_.FullName).TargetPath -ieq $Target })
}


$legacyDir = Join-Path $env:LOCALAPPDATA 'MAAM Taiwan'
$currentDir = $legacyDir
$unexpectedProgramsDir = Join-Path $env:LOCALAPPDATA 'Programs\MAAM Taiwan'
$allDir = Join-Path $env:ProgramFiles 'MAAM Taiwan'
$installDir = if ($Scope -eq 'currentUser') { $currentDir } else { $allDir }
$otherDir = if ($Scope -eq 'currentUser') { $allDir } else { $currentDir }
$root = if ($Scope -eq 'currentUser') { 'HKCU:' } else { 'HKLM:' }
$otherRoot = if ($Scope -eq 'currentUser') { 'HKLM:' } else { 'HKCU:' }
$modeFlag = if ($Scope -eq 'currentUser') { '/CurrentUser' } else { '/AllUsers' }
$menuRoot = if ($Scope -eq 'currentUser') {
    [Environment]::GetFolderPath([Environment+SpecialFolder]::Programs)
} else {
    [Environment]::GetFolderPath([Environment+SpecialFolder]::CommonPrograms)
}
$exe = Join-Path $installDir 'maam-taiwan.exe'
$uninstaller = Join-Path $installDir 'uninstall.exe'
$appData = Join-Path $env:APPDATA 'io.github.alan0830.maam'
$localData = Join-Path $env:LOCALAPPDATA 'io.github.alan0830.maam'
$upstreamData = Join-Path $env:APPDATA 'com.ldjx.accountmanager'
$callbackKey = 'HKCU:\Software\Classes\maam-taiwan-cue'
$originalKey = 'HKCU:\Software\Classes\cuedev'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$app = $null
$originalFixtureCreated = $false
$fixtureCommand = '"C:\MAAM-smoke-fixture-not-an-app.exe" "%1"'
try {
    $evidence.lastPhase = 'runner privilege preflight'
    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    $evidence.elevatedAdministrator = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    Write-Host "Elevated administrator token: $($evidence.elevatedAdministrator)"
    Save-SmokeEvidence
    if ($Scope -eq 'allUsers') {
        Assert-Check 'all-users-requires-existing-elevated-token' ($evidence.elevatedAdministrator)
    }
    $evidence.lastPhase = 'OS information'
    Save-SmokeEvidence
    $os = Get-CimInstance Win32_OperatingSystem -OperationTimeoutSec 15
    $evidence.os = @{ caption=$os.Caption; version=$os.Version; build=$os.BuildNumber; architecture=$os.OSArchitecture }
    Assert-Check 'clean-installed-files' (-not (Test-Path $currentDir) -and -not (Test-Path $unexpectedProgramsDir) -and -not (Test-Path $allDir))
    Assert-Check 'clean-install-records' (@(Get-UninstallRecords 'HKCU:').Count -eq 0 -and @(Get-UninstallRecords 'HKLM:').Count -eq 0)
    Assert-Check 'clean-profile' (-not (Test-Path $appData) -and -not (Test-Path $localData) -and -not (Test-Path $upstreamData))
    Assert-Check 'clean-registry' (-not (Test-Path $callbackKey) -and -not (Test-Path $originalKey) -and -not (Get-ItemProperty -LiteralPath $runKey -Name 'MAAM Taiwan' -ErrorAction SilentlyContinue))

    $Installer = (Resolve-Path -LiteralPath $Installer).Path
    $fileName = [IO.Path]::GetFileName($Installer)
    $line = (Get-Content -LiteralPath $HashFile -Raw).Trim()
    Assert-Check 'digest-manifest-single-entry' ($line -match '^([a-fA-F0-9]{64})\s+([^\r\n]+)$' -and $Matches[2] -ceq $fileName)
    $expectedHash = $Matches[1].ToLowerInvariant()
    $hash = (Get-FileHash -LiteralPath $Installer -Algorithm SHA256).Hash.ToLowerInvariant()
    $evidence.installerSha256 = $hash
    Assert-Check 'verified-installer-sha256' ($hash -ceq $expectedHash)
    $evidence.signatureStatus = (Get-AuthenticodeSignature -FilePath $Installer).Status.ToString()

    if ($PreviousInstaller) {
        # Prior stable release downloaded and pinned by the dedicated workflow.
        $PreviousInstaller = (Resolve-Path -LiteralPath $PreviousInstaller).Path
        $prevName = [IO.Path]::GetFileName($PreviousInstaller)
        $prevLine = (Get-Content -LiteralPath $PreviousHashFile -Raw).Trim()
        Assert-Check 'previous-manifest-single-entry' ($prevLine -match '^([a-fA-F0-9]{64})\s+([^\r\n]+)$' -and $Matches[2] -ceq $prevName)
        $prevExpectedHash = $Matches[1].ToLowerInvariant()
        $previousVersion = if ($LegacyCurrentUser) { '1.1.0' } else { '1.1.1' }
        $previousPin = if ($LegacyCurrentUser) { '1d407a28fdf68315bc27147d35fd26c438d13c203164141e87e89ac0ca59ede5' } else { 'd64176c430f58c0748c165c67e6ae28dcb1df43055f5ccc96b3c1b5fcf4b8de6' }
        $prevHash = (Get-FileHash -LiteralPath $PreviousInstaller -Algorithm SHA256).Hash.ToLowerInvariant()
        $evidence.previousInstallerSha256 = $prevHash
        $evidence.previousVersion = $previousVersion
        Assert-Check 'previous-installer-sha256' ($prevHash -ceq $prevExpectedHash -and $prevHash -ceq $previousPin)
        Assert-Check 'previous-installer-exit-zero' ((Start-Bounded $PreviousInstaller @('/S') 240) -eq 0)
        $previousRecords = @(Get-UninstallRecords 'HKCU:')
        Assert-Check 'previous-version-installed' ($previousRecords.Count -eq 1 -and $previousRecords[0].DisplayVersion -eq $previousVersion -and (Test-Path $exe))
        $app = Start-DirectChild $exe
        Assert-Check 'previous-version-launched' (Wait-Condition { $app.Refresh(); (Test-Path (Join-Path $appData 'accounts.db') -PathType Leaf) -and -not $app.HasExited -and $app.MainWindowHandle -ne [IntPtr]::Zero } 60)
        $app | Stop-Process -Force
        $app.WaitForExit(15000) | Out-Null
        $app = $null
        if ($LegacyCurrentUser) {
            python "$PSScriptRoot/smoke-upgrade-fixture.py" seed (Join-Path $appData 'accounts.db')
            Assert-Check 'synthetic-note-fixture-seeded' ($LASTEXITCODE -eq 0)
        }
        Set-Content -LiteralPath (Join-Path $appData 'ci-upgrade-marker.txt') -Value 'synthetic upgrade fixture'
    }
    $installArgs = if ($PreviousInstaller) { @('/S', '/UPDATE') } elseif ($LegacyCurrentUser) { @('/S') } else { @('/S', $modeFlag) }
    $exitCode = Start-Bounded $Installer $installArgs 240
    $evidence.installerExitCode = $exitCode
    Assert-Check 'installer-exit-zero' ($exitCode -eq 0)
    Assert-Check 'expected-executable' (Test-Path $exe -PathType Leaf)
    Assert-Check 'expected-uninstaller' (Test-Path $uninstaller -PathType Leaf)
    Assert-Check 'sing-box-installed' (Test-Path (Join-Path $installDir 'sing-box.exe') -PathType Leaf)
    Assert-Check 'no-install-in-other-scope' (-not (Test-Path $otherDir) -and -not (Test-Path $unexpectedProgramsDir))
    $records = @(Get-UninstallRecords $root)
    Assert-Check 'uninstall-record-in-correct-hive' ($records.Count -eq 1)
    Assert-Check 'no-uninstall-record-in-other-hive' (@(Get-UninstallRecords $otherRoot).Count -eq 0)
    Assert-Check 'uninstall-record-version' ($records[0].DisplayVersion -eq $ExpectedVersion)
    Assert-Check 'uninstall-record-install-location' ($records[0].InstallLocation.Trim('"') -ieq $installDir)
    Assert-Check 'start-menu-shortcut-correct-scope' (@(Find-Shortcuts $menuRoot $exe).Count -gt 0)

    # Never use real accounts or invoke an OAuth flow.
    $app = Start-DirectChild $exe
    $evidence.launchPidObserved = $true
    Assert-Check 'app-data-created-at-fork-path' (Wait-Condition { Test-Path (Join-Path $appData 'accounts.db') -PathType Leaf } 60)
    Assert-Check 'app-process-survives-startup' (-not $app.HasExited)
    # Main window handle is a limited smoke signal, not a screenshot/visual QA result.
    Assert-Check 'window-handle-observed' (Wait-Condition { $app.Refresh(); -not $app.HasExited -and $app.MainWindowHandle -ne [IntPtr]::Zero } 30)
    Assert-Check 'original-data-not-created' (-not (Test-Path $upstreamData))
    if ($PreviousInstaller) {
        if ($LegacyCurrentUser) {
            python "$PSScriptRoot/smoke-upgrade-fixture.py" verify (Join-Path $appData 'accounts.db')
            Assert-Check 'synthetic-note-fixture-survives-1.1.0-to-1.1.1' ($LASTEXITCODE -eq 0)
        }
        Assert-Check 'upgrade-data-directory-marker-survives' ((Get-Content -LiteralPath (Join-Path $appData 'ci-upgrade-marker.txt') -Raw).Trim() -ceq 'synthetic upgrade fixture')
    }

    # The callback is normally registered only by a Cue login. Install a
    # fictional registry value exactly matching that handler and a separate
    # fake original scheme. This tests uninstaller removal/isolation, not live OAuth.
    $expectedHandler = '"' + $exe + '" --cue-callback "%1"'
    if (Test-Path $callbackKey) {
        Assert-Check 'runtime-handler-if-present-matches-fork' ((Get-Item "$callbackKey\shell\open\command").GetValue('') -ieq $expectedHandler)
        $evidence.callbackFixture = 'runtime handler already present'
    } else {
        foreach ($suffix in @('', '\shell', '\shell\open', '\shell\open\command')) { New-Item -Path "$callbackKey$suffix" -Force | Out-Null }
        Set-Item -LiteralPath "$callbackKey\shell\open\command" -Value $expectedHandler
        $evidence.callbackFixture = 'synthetic matching handler (not live Cue login)'
    }
    Assert-Check 'original-callback-still-absent' (-not (Test-Path $originalKey))
    foreach ($suffix in @('', '\shell', '\shell\open', '\shell\open\command')) { New-Item -Path "$originalKey$suffix" -Force | Out-Null }
    $originalFixtureCreated = $true
    Set-Item -LiteralPath "$originalKey\shell\open\command" -Value $fixtureCommand

    # Synthetic marker for the documented default (silent uninstall retains data).
    $marker = Join-Path $appData 'ci-retain-marker.txt'
    Set-Content -LiteralPath $marker -Value 'synthetic smoke fixture'
    if (-not (Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
    Set-ItemProperty -LiteralPath $runKey -Name 'MAAM Taiwan' -Value ('"' + $exe + '"')

    # The process is our own disposable instance, not any user process.
    if (-not $app.HasExited) { $app | Stop-Process -Force; $app.WaitForExit(15000) | Out-Null }
    $uninstallArgs = if ($LegacyCurrentUser) { @('/S') } else { @('/S', $modeFlag) }
    $unexit = Start-Bounded $uninstaller $uninstallArgs 240
    $evidence.uninstallerExitCode = $unexit
    Assert-Check 'uninstaller-exit-zero' ($unexit -eq 0)
    Assert-Check 'installed-binary-removed' (Wait-Condition { -not (Test-Path $exe) } 20)
    Assert-Check 'uninstaller-removed' (Wait-Condition { -not (Test-Path $uninstaller) } 20)
    Assert-Check 'uninstall-record-removed' (Wait-Condition { @(Get-UninstallRecords $root).Count -eq 0 } 20)
    Assert-Check 'start-menu-shortcut-removed' (@(Find-Shortcuts $menuRoot $exe).Count -eq 0)
    Assert-Check 'fork-callback-removed' (Wait-Condition { -not (Test-Path $callbackKey) } 20)
    Assert-Check 'fork-autostart-removed' (Wait-Condition { -not (Get-ItemProperty -LiteralPath $runKey -Name 'MAAM Taiwan' -ErrorAction SilentlyContinue) } 20)
    Assert-Check 'original-callback-untouched' ((Get-Item "$originalKey\shell\open\command").GetValue('') -ceq $fixtureCommand)
    Assert-Check 'silent-uninstall-retains-fake-user-data' ((Get-Content -LiteralPath $marker -Raw).Trim() -ceq 'synthetic smoke fixture')
    $evidence.completed = $true
} finally {
    if ($null -ne $app -and -not $app.HasExited) { $app | Stop-Process -Force -ErrorAction SilentlyContinue }
    # Remove only our own synthetic marker if still exactly present. The hosted
    # runner is discarded anyway; do not remove profile data to hide behavior.
    if ($originalFixtureCreated -and (Test-Path "$originalKey\shell\open\command")) {
        $actual = (Get-Item "$originalKey\shell\open\command").GetValue('')
        if ($actual -ceq $fixtureCommand) { Remove-Item -LiteralPath $originalKey -Recurse -Force }
    }
    Save-SmokeEvidence
}
