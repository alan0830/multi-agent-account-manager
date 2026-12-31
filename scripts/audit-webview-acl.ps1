# Read-only Windows WebView2 profile ACL check. Does not open cookie databases,
# modify permissions, print file names, usernames, account UUIDs or SID values.
[CmdletBinding()]
param(
  [string]$ProfileRoot,
  [ValidateRange(1, 1000000)][int]$MaxEntries = 200000
)
$ErrorActionPreference = 'Stop'
$report = [ordered]@{
  status = 'NOT_TESTED'
  profilesChecked = 0
  directoriesChecked = 0
  cookieFilesChecked = 0
  unexpectedAccessRules = 0
  unexpectedOwners = 0
  reparsePointsSkipped = 0
  inaccessibleEntries = 0
  entryLimitReached = $false
  privilegedExceptions = @('SYSTEM', 'Administrators')
}
if ([System.Environment]::OSVersion.Platform -ne 'Win32NT') {
  $report | ConvertTo-Json -Compress
  exit 2
}
if ([string]::IsNullOrWhiteSpace($ProfileRoot)) {
  $ProfileRoot = Join-Path $env:APPDATA 'io.github.alan0830.maam\profiles'
}
if (-not (Test-Path -LiteralPath $ProfileRoot -PathType Container)) {
  $report | ConvertTo-Json -Compress
  exit 2
}
$current = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$allowed = @($current, 'S-1-5-18', 'S-1-5-32-544')
# Flag any non-allowlisted principal with data access or rights that can
# replace/delete files or change ownership/permissions. This is deliberately
# conservative (it does not try to infer group membership or deny-ACE precedence).
$rights = [System.Security.AccessControl.FileSystemRights]::ReadData -bor
  [System.Security.AccessControl.FileSystemRights]::WriteData -bor
  [System.Security.AccessControl.FileSystemRights]::AppendData -bor
  [System.Security.AccessControl.FileSystemRights]::Delete -bor
  [System.Security.AccessControl.FileSystemRights]::DeleteSubdirectoriesAndFiles -bor
  [System.Security.AccessControl.FileSystemRights]::ChangePermissions -bor
  [System.Security.AccessControl.FileSystemRights]::TakeOwnership
function Test-EntryAcl([System.IO.FileSystemInfo]$Entry) {
  try {
    $acl = Get-Acl -LiteralPath $Entry.FullName -ErrorAction Stop
    $owner = $acl.GetOwner([System.Security.Principal.SecurityIdentifier]).Value
    if ($allowed -notcontains $owner) { $report.unexpectedOwners++ }
    foreach ($rule in $acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier])) {
      if ($rule.AccessControlType -eq 'Allow' -and
          ($rule.FileSystemRights -band $rights) -ne 0 -and
          $allowed -notcontains $rule.IdentityReference.Value) {
        $report.unexpectedAccessRules++
      }
    }
  } catch {
    # Do not include exception text: it may contain paths or principal names.
    $report.inaccessibleEntries++
  }
}
$stack = [System.Collections.Generic.Stack[System.IO.DirectoryInfo]]::new()
try {
  $root = Get-Item -LiteralPath $ProfileRoot -Force
  if (($root.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
    $report.reparsePointsSkipped++
  } else {
    $stack.Push($root)
  }
} catch { $report.inaccessibleEntries++ }
$entries = 0
while ($stack.Count -gt 0 -and -not $report.entryLimitReached) {
  $dir = $stack.Pop()
  $entries++
  if ($entries -gt $MaxEntries) { $report.entryLimitReached = $true; break }
  $report.directoriesChecked++
  Test-EntryAcl $dir
  try {
    $children = @(Get-ChildItem -LiteralPath $dir.FullName -Force -ErrorAction Stop)
  } catch { $report.inaccessibleEntries++; continue }
  foreach ($child in $children) {
    $entries++
    if ($entries -gt $MaxEntries) { $report.entryLimitReached = $true; break }
    if (($child.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
      $report.reparsePointsSkipped++
      continue
    }
    if ($child.PSIsContainer) {
      if ($dir.FullName -eq $root.FullName) { $report.profilesChecked++ }
      $stack.Push($child)
    } elseif ($child.Name -match '^Cookies(?:-journal|-wal|-shm)?$') {
      $report.cookieFilesChecked++
      Test-EntryAcl $child
    }
  }
}
if ($report.unexpectedAccessRules -gt 0 -or $report.unexpectedOwners -gt 0) {
  $report.status = 'FAIL'
} elseif ($report.reparsePointsSkipped -gt 0 -or $report.inaccessibleEntries -gt 0 -or $report.entryLimitReached) {
  $report.status = 'INCONCLUSIVE'
} elseif ($report.cookieFilesChecked -gt 0 -and $report.profilesChecked -gt 0) {
  $report.status = 'PASS'
}
$report | ConvertTo-Json -Compress
switch ($report.status) {
  'PASS' { exit 0 }
  'FAIL' { exit 1 }
  default { exit 2 }
}
