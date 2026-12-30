<#
.SYNOPSIS
Packages a ready-made tez.exe as an MSI. Builds and signs nothing itself.

.DESCRIPTION
Writes to OutDir:
  tez-v<Version>-windows-x64.msi
  tez-v<Version>-windows-x64.msi.sha256
  tez-v<Version>-windows-x64.msi.json   ProductCode, UpgradeCode, version, SHA-256

To ship a tez.exe signed with your own certificate: sign the exe, run this
script, then sign the MSI. Signing the MSI changes its SHA-256 (not its
ProductCode), so compute the hash again afterwards.

Needs WiX 5.0.2:  dotnet tool install --global wix --version 5.0.2

.EXAMPLE
./packaging/windows/build-msi.ps1 -ExePath C:\signed\tez.exe -Version 1.0.26 -OutDir dist
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $ExePath,
    # major.minor.patch, the same as the exe's.
    [Parameter(Mandatory)] [string] $Version,
    [string] $OutDir = 'dist'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$wixVersion = '5.0.2'

# Windows Installer compares only three fields, up to 255.255.65535.
if ($Version -notmatch '^(\d{1,3})\.(\d{1,3})\.(\d{1,5})$' -or [int]$Matches[1] -gt 255 -or [int]$Matches[2] -gt 255 -or [int]$Matches[3] -gt 65535) {
    throw "-Version must be major.minor.patch (e.g. 1.0.26), got '$Version'"
}

$exe = (Resolve-Path -LiteralPath $ExePath).ProviderPath
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).ProviderPath
$wxs = Join-Path $PSScriptRoot 'tez.wxs'

$info = (Get-Item -LiteralPath $exe).VersionInfo
$exeVersion = '{0}.{1}.{2}' -f $info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart
if ($exeVersion -ne $Version) {
    Write-Warning "tez.exe is version $exeVersion but the MSI will be $Version. Detection rules on the file version will not match."
}

if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
    throw "WiX is not installed. Run: dotnet tool install --global wix --version $wixVersion"
}
$found = "$(& wix --version)".Trim()
if ($found -notmatch "^$([regex]::Escape($wixVersion))(\+|$)") {
    throw "WiX $wixVersion is needed, found '$found'. Run: dotnet tool update --global wix --version $wixVersion --allow-downgrade"
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$out = (Resolve-Path -LiteralPath $OutDir).ProviderPath
$name = "tez-v$Version-windows-x64.msi"
$msi = Join-Path $out $name

& wix build $wxs -arch x64 -pdbtype none -d "Version=$Version" -d "ExePath=$exe" -d "RepoRoot=$root" -out $msi
if ($LASTEXITCODE -ne 0) { throw "wix build failed with exit code $LASTEXITCODE" }

# Read the codes back from the finished MSI, so the JSON can't disagree with
# it. Windows Installer's COM objects have no type information PowerShell can
# rely on, hence InvokeMember.
function Invoke-Com([object] $Object, [string] $Name, [string] $Kind = 'InvokeMethod', [object[]] $Arguments = @()) {
    $Object.GetType().InvokeMember($Name, $Kind, $null, $Object, $Arguments)
}

function Get-MsiProperty([object] $Database, [string] $Property) {
    $view = Invoke-Com $Database 'OpenView' -Arguments @("SELECT ``Value`` FROM ``Property`` WHERE ``Property`` = '$Property'")
    try {
        [void](Invoke-Com $view 'Execute')
        $record = Invoke-Com $view 'Fetch'
        if ($null -eq $record) { throw "The MSI has no $Property property" }
        Invoke-Com $record 'StringData' 'GetProperty' @(1)
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($record)
        [void](Invoke-Com $view 'Close')
    } finally {
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($view)
    }
}

$installer = New-Object -ComObject WindowsInstaller.Installer
$database = Invoke-Com $installer 'OpenDatabase' -Arguments @([string]$msi, 0) # 0 = read-only
try {
    $productCode = Get-MsiProperty $database 'ProductCode'
    $upgradeCode = Get-MsiProperty $database 'UpgradeCode'
    $productVersion = Get-MsiProperty $database 'ProductVersion'
} finally {
    # Lets go of the file, so it can be signed or moved right away.
    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($database)
    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($installer)
}

$sha256 = (Get-FileHash -LiteralPath $msi -Algorithm SHA256).Hash.ToLower()
"$sha256  $name" | Out-File -Encoding ascii -FilePath "$msi.sha256"
[ordered]@{
    file        = $name
    version     = $productVersion
    productCode = $productCode
    upgradeCode = $upgradeCode
    sha256      = $sha256
} | ConvertTo-Json | Out-File -Encoding ascii -FilePath "$msi.json"

Write-Host "$msi`n  ProductCode $productCode`n  UpgradeCode $upgradeCode`n  SHA-256     $sha256"
