## Novità

- Finestra di stampa: **fronte retro**, con rilegatura sul lato lungo (verticale) o sul lato corto (orizzontale). La stampante deve supportarlo; il PDF salvato resta a un lato solo.

Primo porting desktop di Visualizzatore Immagini CP per macOS e Linux, basato sulla versione Windows 3.5.0.

## Installer

- **Windows 10/11 (x64):** `Visualizzatore-Immagini-CP-…-Windows-x64-Setup.exe` installa il programma con collegamenti, associazioni file e la voce "Stampa con" in Esplora risorse. `…-Windows-x64-portable.exe` non richiede installazione. I file non sono firmati: SmartScreen può mostrare un avviso.
- **macOS (Apple Silicon e Intel):** apri il `.dmg` corrispondente e trascina l'app in Applicazioni. Non è notarizzata: al primo avvio usa tasto destro → Apri, oppure Impostazioni di Sistema → Privacy e sicurezza → Apri comunque.
- **Linux, Debian e Ubuntu (amd64 e arm64):** `sudo apt install ./visualizzatore-immagini-cp_<versione>_<arch>.deb`. Per le altre distribuzioni usa il `.tar.gz`.

`SHA256SUMS.txt` contiene le impronte di controllo di ogni file.

Vedi il [README](https://github.com/gsepp86/Visual-IMG-CP-MacOs-Linux#readme) per i requisiti. Per la versione Windows originale, vedi il [repository originale](https://github.com/gsepp86/VISUAL-IMMAGINI-CP/releases).
