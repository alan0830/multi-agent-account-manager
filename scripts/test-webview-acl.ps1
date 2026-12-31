# Synthetic Windows-only fixture. Does not inspect the user's profile.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
if ([System.Environment]::OSVersion.Platform -ne 'Win32NT') {
  throw 'Windows required for ACL test.'
}
$root = Join-Path ([System.IO.Path]::GetTempPath()) ('maam-acl-fixture-' + [guid]::NewGuid().ToString('N'))
$script = Join-Path $PSScriptRoot 'audit-webview-acl.ps1'
$current = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
try {
  New-Item -ItemType Directory -Path $root | Out-Null
  $acl = [System.Security.AccessControl.DirectorySecurity]::new()
  $acl.SetAccessRuleProtection($true, $false)
  $acl.SetOwner($current)
  foreach ($sid in @($current, [System.Security.Principal.SecurityIdentifier]::new('S-1-5-18'))) {
    $rule = [System.Security.AccessControl.FileSystemAccessRule]::new(
      $sid, 'FullControl', 'ContainerInherit,ObjectInherit', 'None', 'Allow')
    $acl.AddAccessRule($rule)
  }
  Set-Acl -LiteralPath $root -AclObject $acl
  $network = Join-Path $root 'synthetic-profile\EBWebView\Default\Network'
  New-Item -ItemType Directory -Path $network -Force | Out-Null
  $cookieFile = Join-Path $network 'Cookies'
  Set-Content -LiteralPath $cookieFile -Value 'fictional-cookie-fixture'
  $engine = (Get-Process -Id $PID).Path
  $safe = (& $engine -NoProfile -File $script -ProfileRoot $root | ConvertFrom-Json)
  if ($LASTEXITCODE -ne 0 -or $safe.status -ne 'PASS' -or $safe.cookieFilesChecked -ne 1) {
    throw 'Expected restrictive synthetic ACL to pass.'
  }
  $bad = Get-Acl -LiteralPath $cookieFile
  $bad.AddAccessRule([System.Security.AccessControl.FileSystemAccessRule]::new(
    [System.Security.Principal.SecurityIdentifier]::new('S-1-5-11'), 'Read', 'Allow'))
  Set-Acl -LiteralPath $cookieFile -AclObject $bad
  $unsafe = (& $engine -NoProfile -File $script -ProfileRoot $root | ConvertFrom-Json)
  if ($LASTEXITCODE -ne 1 -or $unsafe.status -ne 'FAIL' -or $unsafe.unexpectedAccessRules -lt 1) {
    throw 'Expected broad synthetic ACL to fail.'
  }
  Write-Output 'Synthetic WebView ACL audit: restrictive ACL passed; Authenticated Users read ACE rejected.'
} finally {
  if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}

# The malicious synthetic case must exit 1; its expected native exit code
# otherwise survives as LASTEXITCODE in the Actions PowerShell wrapper.
# Reaching here means both assertions and cleanup succeeded.
exit 0
