param([string]$Admin=$env:USERNAME,[string]$Aanvraag,[switch]$PassThru)
$ErrorActionPreference='Stop'
if($Admin -notmatch '^[a-zA-Z0-9_][a-zA-Z0-9_-]*$'){throw 'Ongeldige gebruikersnaam'}
if(!$Aanvraag){$Aanvraag=Read-Host 'Plak alleen de PR1-aanvraag van je eigen Mac'}
if($Aanvraag.Trim() -cnotmatch '^PR1\.([A-Za-z0-9+/]{120,1600}={0,2})$'){throw 'Ongeldige aanvraag'}
$base64=$Matches[1]
$der=[Convert]::FromBase64String($base64)
$pem="-----BEGIN CERTIFICATE REQUEST-----"+[Environment]::NewLine+[Convert]::ToBase64String($der,[Base64FormattingOptions]::InsertLineBreaks)+[Environment]::NewLine+"-----END CERTIFICATE REQUEST-----"
$cmd='set -eu; umask 077; file=$(mktemp); trap ''rm -f "$file"'' EXIT; tr -d "\r" > "$file"; openssl req -in "$file" -verify -noout; openssl req -in "$file" -subject -noout -nameopt RFC2253 | grep -qx "subject=CN=PhotoRelay-Mac"; sudo -n bash /opt/photorelay/approve.sh "$file"'
$certs=@($pem | ssh.exe -o BatchMode=yes -o StrictHostKeyChecking=yes -o UpdateHostKeys=no -o ClearAllForwardings=yes "$Admin@pi.local" $cmd)
if($LASTEXITCODE -or $certs.Count -ne 2){throw 'Koppelen mislukt. Controleer de aanvraag en SSH-toegang op de pc.'}
$ca=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:LOCALAPPDATA\PhotoRelay\ca.der"))
if($certs[1] -cne $ca){throw 'De Pi gebruikt een andere certificaatautoriteit dan de pc.'}
$answer="PR2.$($certs[0]).$ca"
if($PassThru){return $answer}
$answer | Set-Clipboard
Write-Host 'Het PR2-antwoord staat op het klembord. Plak het op de Mac en klik op Koppelen.'
