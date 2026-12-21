#requires -Version 7.2
param([Parameter(Mandatory)][string]$Admin)
$ErrorActionPreference='Stop'
if ($Admin -notmatch '^[a-zA-Z0-9_][a-zA-Z0-9_-]*$'){throw 'Ongeldige gebruikersnaam'}
$dir="$env:LOCALAPPDATA\PhotoRelay"
$exe=Join-Path $PSScriptRoot 'PhotoRelay.exe'
if(!(Test-Path $exe)){throw 'Plaats PhotoRelay.exe naast dit installatiebestand'}
if(Test-Path $dir){throw 'PhotoRelay bestaat al'}
New-Item -ItemType Directory $dir | Out-Null
icacls $dir /inheritance:r /grant:r "$([Security.Principal.WindowsIdentity]::GetCurrent().Name):(OI)(CI)F" "SYSTEM:(OI)(CI)F"
if($LASTEXITCODE){throw 'Maprechten'}
$ec=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
$r=[Security.Cryptography.X509Certificates.CertificateRequest]::new("CN=PhotoRelay-PC",$ec,[Security.Cryptography.HashAlgorithmName]::SHA256)
[IO.File]::WriteAllBytes("$dir\device.key",$ec.ExportPkcs8PrivateKey())
$csr=$r.CreateSigningRequestPem()
$ec.Dispose()
$cmd='set -eu; umask 077; file=$(mktemp); trap ''rm -f "$file"'' EXIT; tr -d "\r" > "$file"; sudo -n bash /opt/photorelay/approve.sh "$file"'
$certs=@($csr | ssh.exe -o BatchMode=yes -o StrictHostKeyChecking=yes -o UpdateHostKeys=no "$Admin@pi.local" $cmd)
if($LASTEXITCODE -or $certs.Count -ne 2){throw 'Certificaataanvraag mislukt'}
[IO.File]::WriteAllBytes("$dir\device.der",[Convert]::FromBase64String($certs[0]))
[IO.File]::WriteAllBytes("$dir\ca.der",[Convert]::FromBase64String($certs[1]))
Set-Content "$dir\host.txt" 'pi.local' -Encoding ascii
Copy-Item $exe "$dir\PhotoRelay.exe"
$start=[Environment]::GetFolderPath('Programs')
$shortcut=(New-Object -ComObject WScript.Shell).CreateShortcut("$start\PhotoRelay.lnk")
$shortcut.TargetPath="$dir\PhotoRelay.exe"
$shortcut.WorkingDirectory=$dir
$shortcut.Save()
$reg='HKCU:\Software\Classes\AppUserModelId\nl.photorelay.desktop'
New-Item $reg -Force | Out-Null
New-ItemProperty $reg -Name DisplayName -Value PhotoRelay -Force | Out-Null
New-ItemProperty $reg -Name IconUri -Value "$dir\PhotoRelay.exe" -Force | Out-Null
Start-Process "$dir\PhotoRelay.exe" -WindowStyle Hidden -ArgumentList '--tray'
