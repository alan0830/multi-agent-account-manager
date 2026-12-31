<#
.SYNOPSIS
  Read-only evidence collector for a disposable Windows 11 VM.
.DESCRIPTION
  Does NOT install/start/uninstall applications, alter registry, read account
  databases or reveal registry handler values. It emits an observed JSON
  snapshot; compare before/after with screenshots for interactive P0 tests.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('before', 'installed', 'after-uninstall', 'after-upgrade', 'other')]
    [string]$Phase,
    [string]$Installer,
    [string]$ChecksumFile
)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Run this read-only collector inside the disposable Windows test VM.' }
if (-not [Environment]::Is64BitOperatingSystem) { throw 'This P0 checklist targets Windows x64.' }
if (-not [Environment]::Is64BitProcess) { throw 'Run 64-bit PowerShell for the expected registry view.' }

$expectedExe = 'maam-taiwan-community-windows-x64-setup.exe'
$bundleId = 'io.github.alan0830.maam'
$product = 'MAAM Taiwan'

function Get-ObservedValue([string]$Path, [string]$Name) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    $key = Get-Item -LiteralPath $Path
    return $key.GetValue($Name, $null)
}
function Get-StringFingerprint([string]$Value) {
    if ([string]::IsNullOrEmpty($Value)) { return $null }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Value)))).Replace('-', '').ToLowerInvariant()
    } finally { $sha.Dispose() }
}
function Test-ChildPath([string]$Value, [string]$Parent) {
    return (-not [string]::IsNullOrEmpty($Value) -and -not [string]::IsNullOrEmpty($Parent) -and
        $Value.StartsWith(($Parent.TrimEnd('\') + '\'), [StringComparison]::OrdinalIgnoreCase))
}
function Get-LocationClass([string]$Location) {
    if (Test-ChildPath $Location $env:LOCALAPPDATA) { return 'LocalAppData' }
    if (Test-ChildPath $Location $env:ProgramFiles) { return 'ProgramFiles' }
    if (Test-ChildPath $Location ${env:ProgramFiles(x86)}) { return 'ProgramFiles(x86)' }
    if ($Location) { return 'custom path (omitted)' }
    return 'unknown'
}

$registryRecords = @(
    @{ scope = 'currentUser'; path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MAAM Taiwan' },
    @{ scope = 'allUsers'; path = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MAAM Taiwan' },
    @{ scope = 'allUsers32bitRegistry'; path = 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\MAAM Taiwan' }
)
$installed = @(
    foreach ($record in $registryRecords) {
        if (-not (Test-Path -LiteralPath $record.path)) { continue }
        $p = Get-ItemProperty -LiteralPath $record.path
        $location = ([string]$p.InstallLocation).Trim('"')
        $validLocation = -not [string]::IsNullOrWhiteSpace($location)
        [ordered]@{
            scope = $record.scope
            displayName = $p.DisplayName
            version = $p.DisplayVersion
            locationClass = Get-LocationClass $location
            expectedFolder = ($validLocation -and (Split-Path -Leaf $location) -ceq $product)
            mainExePresent = ($validLocation -and (Test-Path -LiteralPath (Join-Path $location 'maam-taiwan.exe') -PathType Leaf))
            uninstallerPresent = ($validLocation -and (Test-Path -LiteralPath (Join-Path $location 'uninstall.exe') -PathType Leaf))
        }
    }
)

$wvId = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$wvVersions = @(
    foreach ($path in @(
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$wvId",
        "HKLM:\Software\Microsoft\EdgeUpdate\Clients\$wvId",
        "HKLM:\Software\WOW6432Node\Microsoft\EdgeUpdate\Clients\$wvId"
    )) {
        $version = Get-ObservedValue $path 'pv'
        if ($version) { [string]$version }
    }
)
$startMenu = @()
foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('CommonPrograms'))) {
    if ($folder -and (Test-Path -LiteralPath $folder)) {
        $startMenu += @(Get-ChildItem -LiteralPath $folder -Filter 'MAAM Taiwan.lnk' -File -Recurse -ErrorAction SilentlyContinue)
    }
}

$installEvidence = $null
if ($Installer) {
    $file = Get-Item -LiteralPath $Installer
    if ($file.Name -cne $expectedExe -or $file.PSIsContainer) { throw "Expected $expectedExe." }
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $verified = $null
    if ($ChecksumFile) {
        # Do not execute a checksum utility against unvalidated filenames.
        $sums = @(Get-Content -LiteralPath $ChecksumFile | Where-Object {
            $_ -match '^([a-fA-F0-9]{64})\s+\*?maam-taiwan-community-windows-x64-setup\.exe\s*$'
        })
        if ($sums.Count -ne 1) { throw 'Expected exactly one checksum line for the fixed community installer.' }
        $expected = ($sums[0] -split '\s+')[0].ToLowerInvariant()
        $verified = ($expected -ceq $hash)
        if (-not $verified) { throw 'SHA-256 mismatch. Do not install.' }
    }
    $installEvidence = [ordered]@{
        filename = $file.Name
        bytes = $file.Length
        sha256 = $hash
        checksumVerified = $verified
        authenticodeStatus = [string](Get-AuthenticodeSignature -FilePath $file.FullName).Status
    }
} elseif ($ChecksumFile) { throw '-Installer is required when passing -ChecksumFile.' }

$os = Get-CimInstance Win32_OperatingSystem
$communityCallback = Get-ObservedValue 'HKCU:\Software\Classes\maam-taiwan-cue\shell\open\command' ''
$upstreamCallback = Get-ObservedValue 'HKCU:\Software\Classes\cuedev\shell\open\command' ''
$upstreamMachineCallback = Get-ObservedValue 'HKLM:\Software\Classes\cuedev\shell\open\command' ''
$run = Get-ObservedValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' $product

[ordered]@{
    phase = $Phase
    capturedAtUtc = [DateTime]::UtcNow.ToString('o')
    windows = [ordered]@{ caption = $os.Caption; version = $os.Version; build = $os.BuildNumber; x64 = $true }
    installer = $installEvidence
    installed = $installed
    standardLocationExe = [ordered]@{
        currentUser = Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'MAAM Taiwan\maam-taiwan.exe') -PathType Leaf
        allUsers = Test-Path -LiteralPath (Join-Path $env:ProgramFiles 'MAAM Taiwan\maam-taiwan.exe') -PathType Leaf
    }
    applicationData = [ordered]@{
        roamingCommunityPresent = Test-Path -LiteralPath (Join-Path $env:APPDATA $bundleId) -PathType Container
        localCommunityPresent = Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA $bundleId) -PathType Container
        # Only existence checks, never read or copy the upstream application's data.
        roamingOriginalPresent = Test-Path -LiteralPath (Join-Path $env:APPDATA 'com.ldjx.accountmanager') -PathType Container
    }
    callbacks = [ordered]@{
        communityKeyPresent = Test-Path -LiteralPath 'HKCU:\Software\Classes\maam-taiwan-cue'
        communityHandlerFingerprint = Get-StringFingerprint $communityCallback
        originalUserHandlerFingerprint = Get-StringFingerprint $upstreamCallback
        originalMachineHandlerFingerprint = Get-StringFingerprint $upstreamMachineCallback
    }
    communityAutorunPresent = -not [string]::IsNullOrEmpty($run)
    startMenuShortcutCount = $startMenu.Count
    webView2Versions = @($wvVersions | Sort-Object -Unique)
    note = 'Observed state only; interactive SmartScreen, GUI, WebView2 bootstrap, OAuth and account flows require separate manual evidence.'
} | ConvertTo-Json -Depth 6
