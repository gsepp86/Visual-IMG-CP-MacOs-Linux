# Visualizzatore Immagini CP — macOS e Linux

Lettore di immagini open source di Peppe CP. Questo porting riprende l’interfaccia della [versione Windows 3.5.0](https://github.com/gsepp86/VISUAL-IMMAGINI-CP/releases/tag/v3.5.0), che rimane disponibile nel suo repository originale.

[Scarica l’ultima versione](https://github.com/gsepp86/Visual-IMG-CP-MacOs-Linux/releases/latest).

## Installazione

- **macOS:** scegli lo ZIP *Apple-Silicon* per Mac con chip Apple, o *Intel* per un Mac Intel. Estrai lo ZIP, trascina l’app in Applicazioni e aprila. La build ha come minimo dichiarato macOS 11; non è notarizzata. Se macOS la blocca, verifica provenienza e checksum prima di usare **Impostazioni di Sistema → Privacy e sicurezza → Apri comunque**.
- **Linux:** scegli `x86_64` o `arm64` (`uname -m` restituisce `aarch64` per ARM64). Estrai il `.tar.gz` ed esegui `./visualizzatore-immagini-cp` nella cartella estratta. I binari usano glibc 2.35 o successiva. Servono una sessione X11 o Wayland, OpenGL/EGL (per esempio Mesa), libxkbcommon, libcups e, per le finestre di apertura e salvataggio, `xdg-desktop-portal` con il backend del desktop. CUPS non deve essere in esecuzione per visualizzare immagini o esportare in PDF. Alpine/musl, sistemi più vecchi e altre architetture non sono coperti dai binari: la compilazione da sorgente è possibile dove Rust, CUPS 2 e le dipendenze grafiche sono supportati, ma non è verificata per ogni distribuzione.

Su Debian/Ubuntu, per esempio, `cups` e `cups-client` configurano il servizio e forniscono gli strumenti di stampa; `system-config-printer` è facoltativo. Su Fedora e Arch usa i pacchetti equivalenti del sistema. L’archivio include un file `.desktop` e un’icona: per aggiungere il programma al menu, installa il binario in `~/.local/bin` (nel `PATH`), il desktop entry in `~/.local/share/applications` e l’icona in `~/.local/share/icons/hicolor/512x512/apps` (usa la dimensione reale dell’icona o la cartella `scalable` solo per SVG). Anche da terminale puoi aprire la finestra di stampa con `visualizzatore-immagini-cp --print foto1.jpg foto2.png`.

## Stampa e PDF

Aggiungi la stampante nelle impostazioni del sistema, poi apri **Stampa** per una foto oppure **Stampa tutto** per la cartella o per le schede aperte. Se hai appena aggiunto una coda o modificato i suoi valori predefiniti, premi **Aggiorna stampanti**.

La finestra riusa i controlli Windows: anteprima del primo foglio, N-in-1, ripetizioni, copie, poster, ritaglio, rotazione, margini, formati foto, posizione, zoom, colore, bianco e nero e regolazioni. CUPS riceve pagine già impaginate, senza applicare un secondo N-in-1. La stampa prende formato, bordi e colore dalla coda quando disponibili. Il pulsante delle preferenze apre le impostazioni di stampa del sistema, non il driver Windows. **Salva in PDF** non richiede stampanti; l’annullamento durante la composizione lascia intatto un eventuale PDF già esistente. Su macOS e Linux il messaggio di riuscita indica che CUPS ha accettato il lavoro, non che il foglio sia già uscito; dopo l’invio si può annullare il lavoro dalla coda del sistema.

Le scorciatoie principali sono `Ctrl+O` / `Ctrl+W` e `Ctrl+P` / `Ctrl+Maiusc+P` (su Mac, `⌘` al posto di `Ctrl`). JPEG XL e SVG usano i decoder integrati; per HEIC/AVIF il Mac usa `sips` e i codec del sistema, mentre Linux può usare `heif-convert` (spesso `libheif-examples`) e, per AVIF, `avifdec` (spesso `libavif-bin`). I RAW vengono mostrati tramite l’anteprima JPEG incorporata, se disponibile.

## Compilazione e test

Servono Rust stabile e Cargo. Su macOS, installa gli strumenti da riga di comando di Xcode (`xcode-select --install`). Su Ubuntu 22.04, per compilare: `sudo apt install build-essential pkg-config libcups2-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev`.

```sh
cargo test
cargo build --release
```

Il binario è in `target/release/visualizzatore-immagini-cp`. GitHub Actions compila e testa su macOS Intel e Apple Silicon, e su Ubuntu x86_64 e ARM64. Dopo il successo della matrice, pubblica i quattro archivi e `SHA256SUMS.txt` in GitHub Releases, una volta per versione di `Cargo.toml`.

[Licenza MIT](LICENSE).
