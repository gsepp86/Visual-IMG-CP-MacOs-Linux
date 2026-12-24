//! Stampa: composizione comune, backend GDI su Windows e CUPS su macOS/Linux.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgb, RgbImage, RgbaImage};

use crate::loader;
use crate::util;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    Auto,
    Portrait,
    Landscape,
}

/// Colori della stampa: "Automatico" manda in bianco e nero le foto già in scala di grigi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    Auto,
    Color,
    Gray,
}

/// Fronte retro: un lato solo, oppure entrambi i lati con rilegatura sul lato lungo
/// (verticale) o sul lato corto (orizzontale) del foglio.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Duplex {
    Off,
    LongEdge,
    ShortEdge,
}

/// (file, rotazione in quarti di giro orari, ritaglio normalizzato [x0, y0, x1, y1] se presente)
pub type Item = (PathBuf, u8, Option<[f32; 4]>);

pub struct Job {
    pub printer: String,
    pub items: Vec<Item>,
    pub per_page: usize,
    /// copie della stessa foto nello stesso foglio (1 = nessuna ripetizione)
    pub repeat: u32,
    /// poster: (fogli in orizzontale, fogli in verticale); la foto è distribuita su tutti i fogli
    pub poster: Option<(u32, u32)>,
    pub orientation: Orientation,
    pub margin_mm: f32,
    pub gap_mm: f32,
    /// formato reale della foto in mm (lato corto, lato lungo); None = adatta alla pagina
    pub photo_mm: Option<(f32, f32)>,
    /// (chiaro/scuro, contrasto), entrambi -1..1
    pub tone: (f32, f32),
    /// (saturazione, temperatura colore), entrambi -1..1: contano solo con stampa a colori o automatica
    pub color: (f32, f32),
    /// inverte i colori (negativo), vale anche per il bianco e nero
    pub invert: bool,
    /// numero di copie di ogni foglio (minimo 1)
    pub copies: u32,
    /// colori, bianco e nero (scala di grigi) o automatico
    pub color_mode: ColorMode,
    /// fronte retro: vale per la stampa su carta (il PDF non ne tiene conto)
    pub duplex: Duplex,
    /// Area stampabile (mm), prima dell'orientamento.
    pub page_mm: (f32, f32),
    /// Foglio fisico e bordi non stampabili (CUPS).
    pub paper: Option<Paper>,
    /// posizionamento manuale dell'immagine: Some((offset_x_mm, offset_y_mm, zoom)) per una sola foto per pagina; None = automatico
    pub image_place: Option<(f32, f32, f32)>,
    /// riempi foglio: l'immagine copre tutta l'area stampabile tagliando l'eccesso
    pub fill_page: bool,
    /// formato personalizzato: la misura scelta vale anche oltre il foglio (tagliata)
    pub custom_overflow: bool,
}

pub enum Msg {
    Progress { done: usize, total: usize },
    Done,
    Cancelled,
    Error(String),
}

#[cfg(windows)]
pub fn list_printers() -> (Vec<String>, Option<String>) {
    crate::winprint::list_printers()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn list_printers() -> (Vec<String>, Option<String>) {
    crate::cups_print::list_printers()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn list_printers() -> (Vec<String>, Option<String>) {
    (Vec::new(), None)
}

#[derive(Clone, Copy, Debug)]
pub struct Paper {
    pub size: (f32, f32),
    // left, top, right, bottom in mm, relative to the physical page.
    pub edges: [f32; 4],
}

impl Paper {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn from_cups(w: i32, h: i32, edges: [i32; 4]) -> Option<Self> {
        let [l, t, r, b] = edges.map(i64::from);
        if !(1000..=120000).contains(&w) || !(1000..=120000).contains(&h)
            || l.min(t).min(r).min(b) < 0 || l + r >= i64::from(w) || t + b >= i64::from(h)
        {
            return None;
        }
        Some(Self { size: (w as f32 / 100.0, h as f32 / 100.0), edges: edges.map(|e| e as f32 / 100.0) })
    }

    pub fn printable(self) -> (f32, f32) {
        let [l, t, r, b] = self.edges;
        (self.size.0 - l - r, self.size.1 - t - b)
    }

    pub fn margin(self) -> f32 {
        self.edges.into_iter().fold(0.0, f32::max)
    }
}

pub fn oriented_size(size: (f32, f32), orientation: Orientation) -> (f32, f32) {
    match orientation {
        Orientation::Portrait if size.0 > size.1 => (size.1, size.0),
        Orientation::Landscape if size.0 < size.1 => (size.1, size.0),
        _ => size,
    }
}

/// Foglio orizzontale o verticale. Con "Automatico" sceglie il verso che fa stare più foto a dimensione migliore.
#[allow(clippy::too_many_arguments)]
pub fn sheet_landscape(
    orientation: Orientation,
    cw: i32,
    ch: i32,
    per_page: usize,
    margin: i32,
    gap: i32,
    dims: &[(u32, u32)],
    photo: Option<(f32, f32)>,
) -> bool {
    match orientation {
        Orientation::Portrait => false,
        Orientation::Landscape => true,
        Orientation::Auto => util::auto_landscape(cw, ch, per_page, margin, gap, dims, photo),
    }
}

/// Area stampabile della stampante in mm (A4 se non disponibile).
#[cfg(windows)]
pub fn printer_page_mm(name: Option<&str>) -> (f32, f32) {
    name.and_then(|n| crate::winprint::PrinterDc::open(n).ok())
        .map(|dc| dc.printable_mm())
        .unwrap_or((210.0, 297.0))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn printer_page_mm(_name: Option<&str>) -> (f32, f32) {
    (210.0, 297.0)
}

/// Margine minimo della stampante in mm (5 mm se non disponibile).
#[cfg(windows)]
pub fn printer_min_margin_mm(name: Option<&str>) -> f32 {
    name.and_then(|n| crate::winprint::PrinterDc::open(n).ok())
        .map(|dc| dc.min_margin_mm())
        .unwrap_or(5.0)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn printer_min_margin_mm(_name: Option<&str>) -> f32 {
    5.0
}

/// Colore predefinito della stampante letto dal driver: None se il driver non lo dichiara.
#[cfg(windows)]
pub fn printer_default_color(name: Option<&str>) -> Option<ColorMode> {
    name.and_then(crate::winprint::PrinterDc::default_color)
        .map(|colori| if colori { ColorMode::Color } else { ColorMode::Gray })
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn printer_default_color(_name: Option<&str>) -> Option<ColorMode> {
    None
}

pub type PrinterSettings = ((f32, f32), f32, Option<Paper>, Option<ColorMode>);

pub fn printer_settings(name: &str) -> Result<PrinterSettings, String> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let (paper, color) = crate::cups_print::capabilities(name)?;
        Ok((paper.map(Paper::printable).unwrap_or((210.0, 297.0)), paper.map(Paper::margin).unwrap_or(5.0), paper, color))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Ok((printer_page_mm(Some(name)), printer_min_margin_mm(Some(name)), None, printer_default_color(Some(name))))
    }
}

/// Esegue la stampa in un thread. `notify` sveglia l'interfaccia.
pub fn run(job: Job, cancel: Arc<AtomicBool>, tx: Sender<Msg>, notify: impl Fn()) {
    let msg = match run_inner(&job, &cancel, &tx, &notify) {
        Ok(true) => Msg::Done,
        Ok(false) => Msg::Cancelled,
        Err(e) => Msg::Error(e),
    };
    let _ = tx.send(msg);
    notify();
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn run_inner(job: &Job, cancel: &AtomicBool, tx: &Sender<Msg>, notify: &dyn Fn()) -> Result<bool, String> {
    let temp = tempfile::Builder::new().suffix(".pdf").tempfile().map_err(pdf_error)?;
    if !write_pdf(job, temp.reopen().map_err(pdf_error)?, true, cancel, tx, notify)? || cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    crate::cups_print::submit(&job.printer, temp.path(), job.color_mode, job.duplex)
        .map_err(|e| crate::i18n::fill(crate::i18n::t("Invio alla stampante non riuscito: {}"), &[e]))?;
    Ok(true)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn run_inner(_job: &Job, _cancel: &AtomicBool, _tx: &Sender<Msg>, _notify: &dyn Fn()) -> Result<bool, String> {
    Err(crate::i18n::t("Nessuna stampante disponibile.").to_string())
}

/// Crea un PDF con le stesse pagine che andrebbero alla stampante (funziona su tutti i sistemi).
/// Bloccante: va chiamata in un thread. `notify` serve a svegliare l'interfaccia.
pub fn run_pdf(job: Job, dest: PathBuf, cancel: Arc<AtomicBool>, tx: Sender<Msg>, notify: impl Fn()) {
    let msg = match run_pdf_inner(&job, &dest, &cancel, &tx, &notify) {
        Ok(true) => Msg::Done,
        Ok(false) => Msg::Cancelled,
        Err(e) => Msg::Error(e),
    };
    let _ = tx.send(msg);
    notify();
}

/// Risoluzione delle pagine del PDF: la stessa usata per comporre la stampa.
const PDF_DPI: f32 = 300.0;

fn run_pdf_inner(
    job: &Job,
    dest: &Path,
    cancel: &AtomicBool,
    tx: &Sender<Msg>,
    notify: &dyn Fn(),
) -> Result<bool, String> {
    // Non troncare un PDF esistente se il lavoro è annullato o non riesce.
    let dir = dest.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let temp = tempfile::NamedTempFile::new_in(dir).map_err(pdf_error)?;
    if !write_pdf(job, temp.reopen().map_err(pdf_error)?, false, cancel, tx, notify)? || cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    temp.persist(dest).map_err(|e| pdf_error(e.error))?;
    Ok(true)
}

fn pdf_error(e: std::io::Error) -> String {
    crate::i18n::fill(crate::i18n::t("Impossibile creare il PDF: {}"), &[e.to_string()])
}

fn write_pdf(job: &Job, file: std::fs::File, for_printer: bool, cancel: &AtomicBool, tx: &Sender<Msg>, notify: &dyn Fn()) -> Result<bool, String> {
    if job.items.is_empty() {
        return Err(crate::i18n::t("Nessuna immagine da stampare.").to_string());
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    let (w, h) = oriented_size(job.page_mm, job.orientation);
    let paper = if for_printer { job.paper } else { None };
    let turn = for_printer && (w > h) != (job.page_mm.0 > job.page_mm.1);
    // Riduci i DPI solo per formati insolitamente grandi o poster con molti fogli:
    // il PDF mantiene comunque le stesse misure fisiche.
    let (cols, rows) = job.poster.unwrap_or((1, 1));
    let max_pixels = 40_000_000.0_f32;
    let px_per_mm = (PDF_DPI / 25.4).min((max_pixels / (w * h * cols as f32 * rows as f32)).sqrt());
    let cw = ((w * px_per_mm).round() as i32).max(1);
    let ch = ((h * px_per_mm).round() as i32).max(1);
    let margin = (job.margin_mm * px_per_mm).round() as i32;
    let gap = (job.gap_mm * px_per_mm).round() as i32;
    let photo_px = job.photo_mm.map(|(w, h)| (w * px_per_mm, h * px_per_mm));

    let mut pdf = crate::pdf::PdfBuilder::from_file(file, paper.map(|p| p.size).unwrap_or((w, h))).map_err(pdf_error)?;
    let mut add_page = |sheet: &RgbImage| pdf.add_positioned_page(sheet, paper, turn).map_err(pdf_error);
    if let Some((cols, rows)) = job.poster {
        if !run_pdf_poster(job, cols, rows, (cw, ch), &mut add_page, cancel, tx, notify)? {
            return Ok(false);
        }
    } else {
        let repeat = job.repeat.max(1) as usize;
        let per_page = util::cells_per_page(job.per_page, repeat);
        let pages = util::sheet_pages(&job.items, job.per_page, repeat);
        let copies = job.copies.max(1);
        let total = pages.len() * copies as usize;
        let mut done = 0usize;
        for _ in 0..copies {
            for chunk in &pages {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
                let sheet = compose_sheet(
                    chunk,
                    cw,
                    ch,
                    per_page,
                    job.orientation,
                    margin,
                    gap,
                    photo_px,
                    job.tone,
                    job.color_mode,
                    job.color,
                    job.invert,
                    job.image_place,
                    px_per_mm,
                    job.fill_page,
                    job.custom_overflow,
                )?;
                add_page(&sheet)?;
                done += 1;
                let _ = tx.send(Msg::Progress { done, total });
                notify();
            }
        }
    }
    pdf.finish().map_err(pdf_error)?;
    Ok(true)
}

/// Pagine del PDF per il poster: la stessa foto distribuita su `cols` x `rows` fogli.
#[allow(clippy::too_many_arguments)]
fn run_pdf_poster(
    job: &Job,
    cols: u32,
    rows: u32,
    (cw, ch): (i32, i32),
    add_page: &mut dyn FnMut(&RgbImage) -> Result<(), String>,
    cancel: &AtomicBool,
    tx: &Sender<Msg>,
    notify: &dyn Fn(),
) -> Result<bool, String> {
    let Some((path, rot, crop)) = job.items.first().cloned() else {
        return Err(crate::i18n::t("Nessuna immagine da stampare.").to_string());
    };
    let (cols, rows) = (cols.max(1) as i32, rows.max(1) as i32);
    let (wt, ht) = (cw * cols, ch * rows);
    let img = load_for_print(&path, rot, crop, wt.max(ht) as u32)?;
    let (turn, place) = util::place_photo(util::RectI { x: 0, y: 0, w: wt, h: ht }, img.width(), img.height(), None);
    let img = if turn { img.rotate90() } else { img };
    let mut img = img.resize_exact(place.w as u32, place.h as u32, FilterType::Lanczos3).to_rgb8();
    let gray = want_gray(job.color_mode, &img);
    if gray {
        make_gray(&mut img);
    }
    let lut = util::tone_lut(job.tone.0, job.tone.1);
    let adj = util::ColorAdjust { saturation: job.color.0, warmth: job.color.1, invert: job.invert };
    let copies = job.copies.max(1);
    let total = (cols * rows) as usize * copies as usize;
    let mut done = 0usize;
    for _ in 0..copies {
        for row in 0..rows {
            for col in 0..cols {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
                let sheet = poster_tile(&img, place, col * cw, row * ch, cw, ch, &lut, adj, gray);
                add_page(&sheet)?;
                done += 1;
                let _ = tx.send(Msg::Progress { done, total });
                notify();
            }
        }
    }
    Ok(true)
}

#[cfg(windows)]
fn run_inner(job: &Job, cancel: &AtomicBool, tx: &Sender<Msg>, notify: &dyn Fn()) -> Result<bool, String> {
    use crate::winprint::PrinterDc;

    if job.items.is_empty() {
        return Err(crate::i18n::t("Nessuna immagine da stampare.").to_string());
    }
    let forced = match job.orientation {
        Orientation::Auto => None,
        Orientation::Portrait => Some(false),
        Orientation::Landscape => Some(true),
    };
    // il colore scelto viene imposto anche al driver, così stampa come lo si vede in anteprima
    let driver_color = match job.color_mode {
        ColorMode::Color => Some(true),
        ColorMode::Gray => Some(false),
        ColorMode::Auto => None,
    };
    let dc = PrinterDc::open_with(&job.printer, forced, driver_color, job.duplex)?;
    let (pw, ph) = dc.page_px();
    let (dpi_x, _dpi_y) = dc.dpi();
    if pw <= 0 || ph <= 0 || dpi_x <= 0 {
        return Err(crate::i18n::t("La stampante non ha restituito un'area di stampa valida.").to_string());
    }

    // Si compone a max 300 dpi: oltre non serve e si risparmia memoria; la stampante scala il resto.
    let scale = if dpi_x > 300 { 300.0 / dpi_x as f32 } else { 1.0 };
    let cw = ((pw as f32 * scale).round() as i32).max(1);
    let ch = ((ph as f32 * scale).round() as i32).max(1);
    let px_per_mm = dpi_x as f32 * scale / 25.4;
    let margin = (job.margin_mm * px_per_mm).round() as i32;
    let gap = (job.gap_mm * px_per_mm).round() as i32;
    let photo_px = job.photo_mm.map(|(w, h)| (w * px_per_mm, h * px_per_mm));

    if let Some((cols, rows)) = job.poster {
        return run_poster(job, cols, rows, &dc, (cw, ch), (pw, ph), cancel, tx, notify);
    }
    let repeat = job.repeat.max(1) as usize;
    let per_page = util::cells_per_page(job.per_page, repeat);
    let pages = util::sheet_pages(&job.items, job.per_page, repeat);
    let total = pages.len() * job.copies.max(1) as usize;
    dc.start_doc("Visualizzatore Immagini CP")?;

    let mut done = 0usize;
    // ogni copia ripete tutte le pagine nello stesso ordine
    let order: Vec<&[Item]> = (0..job.copies.max(1)).flat_map(|_| pages.iter().map(|p| p.as_slice())).collect();
    for chunk in order {
        if cancel.load(Ordering::Relaxed) {
            dc.abort_doc();
            return Ok(false);
        }
        let sheet = match compose_sheet(chunk, cw, ch, per_page, job.orientation, margin, gap, photo_px, job.tone, job.color_mode, job.color, job.invert, job.image_place, px_per_mm, job.fill_page, job.custom_overflow) {
            Ok(s) => s,
            Err(e) => {
                dc.abort_doc();
                return Err(e);
            }
        };
        let page_result = (|| -> Result<(), String> {
            dc.start_page()?;
            dc.draw_rgb(sheet.width() as i32, sheet.height() as i32, sheet.as_raw(), pw, ph)?;
            dc.end_page()
        })();
        if let Err(e) = page_result {
            dc.abort_doc();
            return Err(e);
        }
        done += 1;
        let _ = tx.send(Msg::Progress { done, total });
        notify();
    }
    dc.end_doc();
    Ok(true)
}

/// Poster: la stessa foto distribuita su cols x rows fogli, uno per posizione, in ordine di lettura.
#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn run_poster(
    job: &Job,
    cols: u32,
    rows: u32,
    dc: &crate::winprint::PrinterDc,
    (cw, ch): (i32, i32),
    (pw, ph): (i32, i32),
    cancel: &AtomicBool,
    tx: &Sender<Msg>,
    notify: &dyn Fn(),
) -> Result<bool, String> {
    let Some((path, rot, crop)) = job.items.first().cloned() else {
        return Err(crate::i18n::t("Nessuna immagine da stampare.").to_string());
    };
    let (cols, rows) = (cols.max(1) as i32, rows.max(1) as i32);
    // area del poster: tutti i fogli affiancati (ogni foglio è la sua area stampabile)
    let (wt, ht) = (cw * cols, ch * rows);
    let img = load_for_print(&path, rot, crop, wt.max(ht) as u32)?;
    let (turn, place) = util::place_photo(util::RectI { x: 0, y: 0, w: wt, h: ht }, img.width(), img.height(), None);
    let img = if turn { img.rotate90() } else { img };
    let mut img = img.resize_exact(place.w as u32, place.h as u32, FilterType::Lanczos3).to_rgb8();
    let gray = want_gray(job.color_mode, &img);
    if gray {
        make_gray(&mut img);
    }
    let lut = util::tone_lut(job.tone.0, job.tone.1);
    let adj = util::ColorAdjust { saturation: job.color.0, warmth: job.color.1, invert: job.invert };
    let copies = job.copies.max(1);
    let total = (cols * rows) as usize * copies as usize;
    dc.start_doc("Visualizzatore Immagini CP")?;
    let mut done = 0usize;
    for _ in 0..copies {
        for row in 0..rows {
            for col in 0..cols {
                if cancel.load(Ordering::Relaxed) {
                    dc.abort_doc();
                    return Ok(false);
                }
                let sheet = poster_tile(&img, place, col * cw, row * ch, cw, ch, &lut, adj, gray);
                let page_result = (|| -> Result<(), String> {
                    dc.start_page()?;
                    dc.draw_rgb(sheet.width() as i32, sheet.height() as i32, sheet.as_raw(), pw, ph)?;
                    dc.end_page()
                })();
                if let Err(e) = page_result {
                    dc.abort_doc();
                    return Err(e);
                }
                done += 1;
                let _ = tx.send(Msg::Progress { done, total });
                notify();
            }
        }
    }
    dc.end_doc();
    Ok(true)
}

/// Parte del poster che cade in un foglio. `place` è la foto nel poster, (tx, ty) l'angolo del foglio.
#[cfg_attr(not(windows), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
fn poster_tile(
    img: &RgbImage,
    place: util::RectI,
    tx: i32,
    ty: i32,
    cw: i32,
    ch: i32,
    lut: &[u8; 256],
    adj: util::ColorAdjust,
    gray: bool,
) -> RgbImage {
    let mut out = RgbImage::from_pixel(cw as u32, ch as u32, Rgb([255, 255, 255]));
    let x0 = place.x.max(tx);
    let y0 = place.y.max(ty);
    let x1 = (place.x + place.w).min(tx + cw);
    let y1 = (place.y + place.h).min(ty + ch);
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let mut part = imageops::crop_imm(img, (x0 - place.x) as u32, (y0 - place.y) as u32, (x1 - x0) as u32, (y1 - y0) as u32).to_image();
    for px in part.pixels_mut() {
        let [r, g, b] = px.0;
        let (r, g, b) = (lut[r as usize], lut[g as usize], lut[b as usize]);
        px.0 = if gray {
            let y = adj.apply_gray(luma(r, g, b));
            [y, y, y]
        } else {
            adj.apply([r, g, b])
        };
    }
    imageops::overlay(&mut out, &part, (x0 - tx) as i64, (y0 - ty) as i64);
    out
}

/// Compone una pagina intera (RGB) di dimensioni esatte `cw` x `ch`.
/// Le celle senza immagine (ultima pagina o file illeggibili) restano bianche.
#[cfg_attr(not(windows), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub fn compose_sheet(
    chunk: &[Item],
    cw: i32,
    ch: i32,
    per_page: usize,
    orientation: Orientation,
    margin: i32,
    gap: i32,
    photo_px: Option<(f32, f32)>,
    tone: (f32, f32),
    color_mode: ColorMode,
    color: (f32, f32),
    invert: bool,
    image_place: Option<(f32, f32, f32)>,
    px_per_mm: f32,
    fill_page: bool,
    custom_overflow: bool,
) -> Result<RgbImage, String> {
    // lato massimo utile: non serve decodificare più della pagina intera;
    // con il posizionamento manuale serve la piena risoluzione, così la
    // dimensione in millimetri e la parte scelta sono quelle dell'anteprima
    let max_side = if image_place.is_some() { u32::MAX } else { cw.max(ch).max(1) as u32 };

    // decodifica a gruppi di 4 in parallelo (limita la memoria con 12 o 16 foto per pagina)
    let mut decoded: Vec<Result<DynamicImage, String>> = Vec::with_capacity(chunk.len());
    for group in chunk.chunks(4) {
        let part: Vec<Result<DynamicImage, String>> = std::thread::scope(|s| {
            let handles: Vec<_> = group
                .iter()
                .map(|(path, rot, crop)| {
                    let path = path.clone();
                    let rot = *rot;
                    let crop = *crop;
                    s.spawn(move || load_for_print(&path, rot, crop, max_side))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err(crate::i18n::t("errore interno").to_string())))
                .collect()
        });
        decoded.extend(part);
    }

    if !decoded.is_empty() && decoded.iter().all(Result::is_err) {
        return Err(decoded.into_iter().find_map(Result::err).unwrap_or_default());
    }
    let dims: Vec<(u32, u32)> = decoded.iter().filter_map(|r| r.as_ref().ok()).map(|i| (i.width(), i.height())).collect();
    let landscape = sheet_landscape(orientation, cw, ch, per_page, margin, gap, &dims, photo_px);

    // celle già nell'orientamento della stampante: stessa geometria dell'anteprima
    let cells = util::page_cells(cw, ch, per_page, landscape, margin, gap);
    let lut = util::tone_lut(tone.0, tone.1);
    let adj = util::ColorAdjust { saturation: color.0, warmth: color.1, invert };
    let mut sheet = RgbaImage::from_pixel(cw as u32, ch as u32, image::Rgba([255, 255, 255, 255]));
    for (i, (img, cell)) in decoded.into_iter().zip(cells.iter()).enumerate() {
        if let Ok(img) = img {
            let manual = image_place.filter(|_| i == 0 && chunk.len() == 1);
            let (turn, r) = if let Some((ox, oy, zoom)) = manual {
                // stessa geometria dell'anteprima; può uscire dal foglio, tagliata
                (false, util::manual_rect(img.width(), img.height(), px_per_mm, margin, (ox, oy), zoom, (cw, ch)))
            } else if fill_page {
                // riempi foglio: copre tutta la cella, l'eccesso viene tagliato
                util::place_photo_fill(*cell, img.width(), img.height())
            } else if custom_overflow {
                // formato personalizzato anche oltre il foglio, centrato e tagliato
                util::place_photo_custom(*cell, img.width(), img.height(), photo_px)
            } else {
                // ogni foto sceglie il verso che la fa stare più grande nella cella
                util::place_photo(*cell, img.width(), img.height(), photo_px)
            };
            let img = if turn { img.rotate90() } else { img };
            // solo la parte che cade sul foglio: il resto (ingrandimento oltre il
            // foglio, riempi foglio, formato personalizzato grande) viene tagliato,
            // senza comporre in memoria l'immagine intera ingrandita
            let (x0, y0) = (r.x.max(0), r.y.max(0));
            let (x1, y1) = ((r.x + r.w).min(cw), (r.y + r.h).min(ch));
            if x1 <= x0 || y1 <= y0 || r.w <= 0 || r.h <= 0 {
                continue;
            }
            let (iw, ih) = (img.width() as f64, img.height() as f64);
            let sx0 = (((x0 - r.x) as f64 / r.w as f64) * iw).floor().clamp(0.0, iw - 1.0) as u32;
            let sy0 = (((y0 - r.y) as f64 / r.h as f64) * ih).floor().clamp(0.0, ih - 1.0) as u32;
            let sx1 = (((x1 - r.x) as f64 / r.w as f64) * iw).ceil().clamp(sx0 as f64 + 1.0, iw) as u32;
            let sy1 = (((y1 - r.y) as f64 / r.h as f64) * ih).ceil().clamp(sy0 as f64 + 1.0, ih) as u32;
            let img = img.crop_imm(sx0, sy0, sx1 - sx0, sy1 - sy0);
            let gray = want_gray(color_mode, &img.thumbnail(128, 128).to_rgb8());
            let mut small = img.resize_exact((x1 - x0) as u32, (y1 - y0) as u32, FilterType::Lanczos3).to_rgba8();
            for px in small.pixels_mut() {
                let [r, g, b, a] = px.0;
                let (r, g, b) = (lut[r as usize], lut[g as usize], lut[b as usize]);
                px.0 = if gray {
                    let y = adj.apply_gray(luma(r, g, b));
                    [y, y, y, a]
                } else {
                    let [r, g, b] = adj.apply([r, g, b]);
                    [r, g, b, a]
                };
            }
            imageops::overlay(&mut sheet, &small, x0 as i64, y0 as i64);
        }
    }
    Ok(DynamicImage::ImageRgba8(sheet).to_rgb8())
}

/// Luminanza (scala di grigi) di un pixel.
#[cfg_attr(not(windows), allow(dead_code))]
fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114 + 500) / 1000) as u8
}

/// Trasforma l'immagine in scala di grigi.
#[cfg_attr(not(windows), allow(dead_code))]
fn make_gray(img: &mut RgbImage) {
    for px in img.pixels_mut() {
        let y = luma(px.0[0], px.0[1], px.0[2]);
        px.0 = [y, y, y];
    }
}

/// Vero se la foto è (quasi) già in scala di grigi: usato dal modo "Automatico".
#[cfg_attr(not(windows), allow(dead_code))]
fn is_gray(img: &RgbImage) -> bool {
    let total = img.width() as usize * img.height() as usize;
    if total == 0 {
        return true;
    }
    let step = (total / 40000).max(1);
    let mut checked = 0usize;
    let mut colored = 0usize;
    for (i, px) in img.pixels().enumerate() {
        if i % step != 0 {
            continue;
        }
        checked += 1;
        let [r, g, b] = px.0;
        if r.max(g).max(b) - r.min(g).min(b) > 18 {
            colored += 1;
        }
    }
    checked == 0 || colored * 100 <= checked
}

/// Vero se questa foto va stampata in scala di grigi.
#[cfg_attr(not(windows), allow(dead_code))]
fn want_gray(mode: ColorMode, img: &RgbImage) -> bool {
    match mode {
        ColorMode::Color => false,
        ColorMode::Gray => true,
        ColorMode::Auto => is_gray(img),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn load_for_print(path: &std::path::Path, rot: u8, crop: Option<[f32; 4]>, max_side: u32) -> Result<DynamicImage, String> {
    let mut img = loader::decode(path)?;
    img = match rot % 4 {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    };
    // ritaglio sull'immagine a piena risoluzione, poi riduzione: così i dettagli restano nitidi
    if let Some(c) = crop {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let x0 = (c[0].clamp(0.0, 1.0) * w).floor() as u32;
        let y0 = (c[1].clamp(0.0, 1.0) * h).floor() as u32;
        let x1 = ((c[2].clamp(0.0, 1.0) * w).ceil() as u32).min(img.width());
        let y1 = ((c[3].clamp(0.0, 1.0) * h).ceil() as u32).min(img.height());
        if x1 > x0 && y1 > y0 {
            img = img.crop_imm(x0, y0, x1 - x0, y1 - y0);
        }
    }
    if img.width().max(img.height()) > max_side {
        img = img.resize(max_side, max_side, FilterType::Triangle);
    }
    Ok(img)
}
