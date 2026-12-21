param([Parameter(Mandatory)][string]$Admin,[string]$PublicKey)
$ErrorActionPreference='Stop'
if ($Admin -notmatch '^[a-zA-Z0-9_][a-zA-Z0-9_-]*$'){throw 'Ongeldige gebruikersnaam'}
if(!$PublicKey){$PublicKey=Read-Host 'Plak alleen de openbare SSH-sleutel uit Opdrachten'}
if ($PublicKey.Trim() -notmatch '^(ssh-ed25519|ssh-rsa|ecdsa-sha2-nistp(256|384|521)) ([A-Za-z0-9+/]+={0,2})(?:\s+.*)?$') {
    throw 'Geen geldige openbare SSH-sleutel'
}
$key=$Matches[1]+' '+$Matches[3]
$cmd='set -eu; umask 077; file=$(mktemp); trap ''rm -f "$file"'' EXIT; tr -d "\r" > "$file"; ssh-keygen -l -f "$file"; sudo -n install -m 644 "$file" /etc/photorelay/phone.pub'
$key | ssh.exe -o BatchMode=yes -o StrictHostKeyChecking=yes -o UpdateHostKeys=no -o ClearAllForwardings=yes "$Admin@pi.local" $cmd
if ($LASTEXITCODE -ne 0){throw 'Koppelen mislukt. Controleer de SSH-verbinding met de Pi.'}
Write-Output 'De iPhone is gekoppeld. De vorige telefoonsleutel is vervangen.'
