<#
.SYNOPSIS
Installs, upgrades and removes Tez on this computer and checks every step.

.DESCRIPTION
For CI (needs administrator rights and a computer without Tez): installs
OldMsi, upgrades to NewMsi, checks that going back is refused, uninstalls.
Sample files in Documents\tez and %APPDATA%\tez must survive unchanged.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $OldMsi,
    [Parameter(Mandatory)] [string] $NewMsi,
    # The tez.exe that was packaged.
    [Parameter(Mandatory)] [string] $ExePath,
    [Parameter(Mandatory)] [string] $LogDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$installDir = Join-Path $env:ProgramFiles 'Tez'
$startMenu = [Environment]::GetFolderPath('CommonPrograms')
$desktops = 'CommonDesktopDirectory', 'Desktop' | ForEach-Object { [Environment]::GetFolderPath($_) } | Where-Object { $_ }
$dataDirs = (Join-Path ([Environment]::GetFolderPath('MyDocuments', 'Create')) 'tez'), (Join-Path $env:APPDATA 'tez')
$old = Get-Content -Raw "$OldMsi.json" | ConvertFrom-Json
$new = Get-Content -Raw "$NewMsi.json" | ConvertFrom-Json
$exeHash = (Get-FileHash -LiteralPath $ExePath).Hash

function Assert([bool] $Ok, [string] $What) {
    if (-not $Ok) { throw "FAILED: $What" }
    Write-Host "  ok  $What"
}

function Invoke-Msi([string] $Step, [string] $Arguments, [int] $Expected = 0) {
    Write-Host "$Step`: msiexec $Arguments"
    $log = Join-Path $LogDir "$Step.log"
    $p = Start-Process msiexec.exe -ArgumentList "$Arguments /qn /norestart /l*v `"$log`"" -Wait -PassThru
    if ($p.ExitCode -ne $Expected) { Get-Content $log -Tail 60 | Write-Host }
    Assert ($p.ExitCode -eq $Expected) "exit code $($p.ExitCode), expected $Expected"
}

# Tez's entries in the installed apps list, 64-bit and 32-bit.
function Get-ArpEntries {
    $keys = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
    @(Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Tez' })
}

function Assert-Installed($Expected) {
    foreach ($file in 'tez.exe', 'LICENSE', 'THIRD_PARTY_LICENSES.txt', 'fonts\Inter-OFL.txt', 'fonts\JetBrainsMono-OFL.txt', 'fonts\Newsreader-OFL.txt') {
        Assert (Test-Path -LiteralPath (Join-Path $installDir $file)) "$file is installed"
    }
    Assert ((Get-FileHash -LiteralPath (Join-Path $installDir 'tez.exe')).Hash -eq $exeHash) 'tez.exe is the packaged one'

    $reg = Get-ItemProperty 'HKLM:\Software\Tez'
    Assert ($reg.InstallDir.TrimEnd('\') -eq $installDir) "registry InstallDir is $($reg.InstallDir)"
    Assert ($reg.Version -eq $Expected.version) "registry Version is $($reg.Version)"

    $lnk = Join-Path $startMenu 'Tez.lnk'
    Assert (Test-Path -LiteralPath $lnk) 'Start menu shortcut exists for all users'
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
    Assert ($target -eq (Join-Path $installDir 'tez.exe')) "shortcut opens $target"
    $appId = (New-Object -ComObject Shell.Application).NameSpace($startMenu).ParseName('Tez.lnk').ExtendedProperty('System.AppUserModel.ID')
    Assert ($appId -eq 'Tez.Notes') "shortcut AppUserModelID is '$appId'"
    foreach ($desktop in $desktops) { Assert (-not (Test-Path -LiteralPath (Join-Path $desktop 'Tez.lnk'))) "no shortcut in $desktop" }

    $arp = @(Get-ArpEntries)
    Assert ($arp.Count -eq 1) "installed apps list has $($arp.Count) Tez entry"
    Assert ($arp[0].PSChildName -eq $Expected.productCode) "its ProductCode is $($arp[0].PSChildName)"
    Assert ($arp[0].DisplayVersion -eq $Expected.version) "its version is $($arp[0].DisplayVersion)"
    Assert ($arp[0].Publisher -eq 'Tez') 'its publisher is Tez'
    Assert ($arp[0].URLInfoAbout -eq 'https://github.com/eroberer/tez-notes') 'it links to the project'
}

function Get-DataHashes {
    @(Get-ChildItem $dataDirs -Recurse -File | Sort-Object FullName | ForEach-Object { "$($_.FullName) $((Get-FileHash -LiteralPath $_.FullName).Hash)" }) -join "`n"
}

Assert ([version]$old.version -lt [version]$new.version) "$($old.version) is older than $($new.version)"
Assert ($old.productCode -ne $new.productCode) 'each version has its own ProductCode'
Assert ($old.upgradeCode -eq $new.upgradeCode) 'both versions have the same UpgradeCode'
# Never run over a real installation or real notes.
Assert (@(Get-ArpEntries).Count -eq 0 -and -not (Test-Path -LiteralPath $installDir)) 'Tez is not installed yet'
foreach ($dir in $dataDirs) { Assert (-not (Test-Path -LiteralPath $dir)) "$dir does not exist yet" }

New-Item -ItemType Directory -Path $LogDir -Force | Out-Null
foreach ($file in 'notes\tez.db', 'attachments\sample.txt', 'backups\sample.zip') {
    $path = Join-Path $dataDirs[0] $file
    New-Item -ItemType Directory -Path (Split-Path $path) -Force | Out-Null
    Set-Content -LiteralPath $path -Value "sample $file"
}
New-Item -ItemType Directory -Path $dataDirs[1] -Force | Out-Null
Set-Content -LiteralPath (Join-Path $dataDirs[1] 'locations.txt') -Value 'sample locations'
$before = Get-DataHashes
Assert (($before -split "`n").Count -eq 4) 'sample user files are in place'

Invoke-Msi 'install' "/i `"$OldMsi`""
Assert-Installed $old
Invoke-Msi 'upgrade' "/i `"$NewMsi`""
Assert-Installed $new
Invoke-Msi 'downgrade' "/i `"$OldMsi`"" 1603
Assert ((Get-Content -Raw (Join-Path $LogDir 'downgrade.log')) -match 'A newer version of Tez is already installed') 'the downgrade error says why'
Assert-Installed $new

Invoke-Msi 'uninstall' "/x $($new.productCode)"
Assert (-not (Test-Path -LiteralPath $installDir)) 'Program Files\Tez is gone'
Assert (-not (Test-Path -LiteralPath (Join-Path $startMenu 'Tez.lnk'))) 'the shortcut is gone'
Assert (-not (Test-Path 'HKLM:\Software\Tez')) 'HKLM\Software\Tez is gone'
Assert (@(Get-ArpEntries).Count -eq 0) 'the installed apps list has no Tez'
Assert ((Get-DataHashes) -eq $before) 'user files in Documents\tez and %APPDATA%\tez are unchanged'

$dataDirs | Remove-Item -Recurse -Force
Write-Host 'MSI test passed'
