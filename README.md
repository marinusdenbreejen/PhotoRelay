# PhotoRelay

Deel JPEG- en PNG-foto’s vanuit Apple Opdrachten met alle verbonden Windows-computers op je eigen netwerk. Een Raspberry Pi geeft de foto’s direct door. Geen webserver, externe tunnel of offline wachtrij. De Mac-versie volgt later.

## Shortcut ondertekenen op je Mac

Open Terminal in de gekloonde repository en voer uit:

```bash
git pull --ff-only
bash Onderteken.command
```

Finder toont **Naar computer.shortcut**. Zet dit bestand in iCloud Drive en open het op de iPhone. Koppel daarna de openbare SSH-sleutel zoals beschreven bij stap 8. De stappen 1 tot en met 7 zijn al ingebouwd. Apple ontvangt bij ondertekening de opdracht ter validatie.

## Gebruik op de iPhone

1. Maak in **Opdrachten** de opdracht **Naar computer**. Schakel in de details **Toon in deelpaneel** in en beperk de invoer tot afbeeldingen.
2. Voeg **Herhaal met elk onderdeel** toe voor de invoer van de opdracht.
3. Vraag in de lus met **Haal details van afbeeldingen op** de bestandsextensie op van het herhalingsonderdeel. Gebruik **Als**. Bij png of PNG converteer je het herhalingsonderdeel naar PNG, anders naar JPEG (hoge kwaliteit). Daarmee wordt ook HEIC omgezet. Schakel zo nodig het bewaren van metadata uit.
4. Codeer het **Als-resultaat** met **Base64**. Kies bij regeleinden **Geen**. Dit moet de laatste actie binnen de lus zijn.
5. Voeg na de lus **Combineer tekst** toe. Combineer de herhalingsresultaten met nieuwe regels, één foto per regel.
6. Voeg **Voer script uit via SSH** toe. Kies de Pi als host, poort **49221**, gebruiker **photoin** en een SSH-sleutel. Het script bevat alleen het woord `receive`. Selecteer **Gecombineerde tekst** als **invoer** (stdin) van deze actie. Plaats de fotogegevens niet in het scriptveld.
7. Toon het SSH-resultaat met **Toon resultaat**. Geef zo nodig toestemming voor lokaal netwerk en het uitvoeren van scripts.
8. Koppel de publieke sleutel via een vertrouwde beheersessie. Controleer bij de eerste verbinding de vingerafdruk van de uploadserver via `sudo ssh-keygen -lf /etc/photorelay/host_key.pub` op de Pi. Accepteer geen afwijkende hostidentiteit.

Maximaal 24 MiB per foto na conversie, maximaal 50 per opdracht en 180 seconden per sessie. Begin met één screenshot. De telefoon houdt bij grote selecties tijdelijk veel data in het geheugen. Voor iedere foto geeft de server aan hoeveel apparaten deze daadwerkelijk opsloegen. Het klembord bevat bij meerdere foto's de laatste foto.

## Installatie

De broncode bevat geen apparaat- of privésleutels. De meegeleverde releasesleutel is openbaar. Gebruik bij een eigen fork een eigen Ed25519-sleutel en pas het repositoryadres in src/lib.rs aan. De GitHub-workflow bouwt met Rust voor ARM64 Linux en Windows x64 met WebView2.

* Op de Pi zijn OpenSSH, OpenSSL, systemd en bash nodig. Kopieer de bestanden uit pi/ naar een eigen setupmap. Voer daar eenmalig `sudo bash provision.sh` uit. Installeer de vertrouwde ARM64-binary als /opt/photorelay/relay met eigenaar root en rechten 755. Activeer met `sudo systemctl enable --now photorelay photorelay-ssh photorelay-update.timer`.
* Installeer het Windows-programma met Install-PC.ps1. Het script vereist PowerShell 7 en reeds geverifieerde SSH-beheertoegang. Het genereert lokaal een eigen P-256-sleutel en laat alleen het certificaatverzoek ondertekenen op de Pi. De standaardhost is pi.local. De pc opent uitgaand een mTLS-verbinding op poort 49222.
* De iPhone gebruikt een apart account zonder interactieve shell via de uploadpoort. Via de normale SSH-beheerverbinding kan de beheerder één publieke sleutel installeren als /etc/photorelay/phone.pub. Maak dit bestand leeg om de telefoon te ontkoppelen. Trek een pc in door zijn certificaat-hash (SHA-256, kleine letters) uit /etc/photorelay/allowed te verwijderen. Herstart photorelay om alle verbindingen meteen te sluiten.
* De Pi beëindigt beide versleutelde verbindingen en kan de foto in het geheugen lezen. Er worden geen fotobestanden aangemaakt op de Pi. Systeemswap is mogelijk. Beperk beide poorten tot het vertrouwde lokale netwerk.
* Windows bewaart foto’s lokaal en kan ze naar het klembord kopiëren. Houd rekening met klembordgeschiedenis en cloudsynchronisatie van Windows. De app verwijdert standaard na zeven dagen alleen eigen ongewijzigde bestanden. Verplaats blijvende foto’s uit de ontvangstmap.
* De updatecontrole raadpleegt dagelijks GitHub Releases. Elke binary vereist een Ed25519-handtekening over de UTF-8-tekst `vX.Y.Z/bestandsnaam`, een LF en de exacte bytes. Windows activeert de nieuwe versie na afsluiten en opnieuw starten. De Pi herstart de service na een update. De eerste installatie vereist een vertrouwde download.

## Ontwikkeling

Gebruik `cargo test --lib` en `cargo build --release --bin relay` op Linux of `cargo build --release --bin PhotoRelay` op Windows met Visual Studio C++ Build Tools. De Tauri-interface gebruikt lokale HTML, CSS en JavaScript zonder npm-build. Het Pi-proces gebruikt rustls en een afzonderlijke OpenSSH-instantie met ForceCommand. Het protocol bestaat uit een 32-bits big-endian lengte, fotobytes en één bevestigingsbyte (1 bij succes). Lege frames zijn een verbindingscontrole.


## Releases

Kies voor elke release een hoger versienummer in Cargo.toml en de interface. Gebruik na controle van de artefacten vanuit de projectmap `node sign-release.cjs MAP vX.Y.Z PRIVESLEUTEL`. De map bevat alleen de te publiceren binaries PhotoRelay.exe en relay. Bewaar de Ed25519 PKCS8 PEM-privésleutel afzonderlijk en gebruik een beveiligde back-up. Upload beide binaries met hun .sig-bestanden naar de overeenkomstige GitHub Release. De updater accepteert uitsluitend een hoger versienummer met een geldige handtekening voor dat bestand en die versie.
