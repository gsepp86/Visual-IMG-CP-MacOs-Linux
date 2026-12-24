## Novità della 3.8.1

- **Tastiera nelle finestre**: **Invio** conferma l'azione principale (per esempio Stampa), **Esc** annulla o chiude, **Tab** e **Maiusc+Tab** si spostano tra campi e pulsanti. Invio non scarta mai i ritagli da solo; Impostazioni, Info e Ritagli sono ora finestre modali con pulsante Chiudi.

## Novità della 3.8.0

- Stampa: nuova modalità **Riempi foglio (taglia l'eccesso)**, come il visualizzatore immagini di Windows: l'immagine copre tutto il foglio fino ai margini della stampante e la parte in eccesso viene tagliata.
- Stampa: con il formato **Personalizzato** e con il **posizionamento manuale** l'immagine può ora ingrandirsi anche oltre il foglio; trascinando nell'anteprima si sceglie quale parte stampare e la parte fuori dal foglio viene tagliata.
- Menu File: **Copia immagine** (Ctrl+C) copia l'immagine vera negli appunti e **Condividi** apre la condivisione di sistema su Windows e macOS; su Linux copia il file negli appunti, pronto da incollare dove si vuole condividerlo.

Primo porting desktop di Visualizzatore Immagini CP per macOS e Linux, basato sulla versione Windows 3.5.0.

## Installer

- **Windows 10/11 (x64):** `Visualizzatore-Immagini-CP-…-Windows-x64-Setup.exe` installa il programma con collegamenti, associazioni file e la voce "Stampa con" in Esplora risorse. `…-Windows-x64-portable.exe` non richiede installazione. I file non sono firmati: SmartScreen può mostrare un avviso.
- **macOS (Apple Silicon e Intel):** apri il `.dmg` corrispondente e trascina l'app in Applicazioni. Non è notarizzata: al primo avvio usa tasto destro → Apri, oppure Impostazioni di Sistema → Privacy e sicurezza → Apri comunque.
- **Linux, Debian e Ubuntu (amd64 e arm64):** `sudo apt install ./visualizzatore-immagini-cp_<versione>_<arch>.deb`. Per le altre distribuzioni usa il `.tar.gz`.

`SHA256SUMS.txt` contiene le impronte di controllo di ogni file.

Vedi il [README](https://github.com/gsepp86/Visual-IMG-CP-MacOs-Linux#readme) per i requisiti. Per la versione Windows originale, vedi il [repository originale](https://github.com/gsepp86/VISUAL-IMMAGINI-CP/releases).
