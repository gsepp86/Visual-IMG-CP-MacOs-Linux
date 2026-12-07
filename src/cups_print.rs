//! Coda CUPS locale o remota configurata dal sistema (macOS e Linux).
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use crate::i18n::{fill, t};
use crate::print::{ColorMode, Duplex, Paper};

#[repr(C)]
struct OptionC {
    name: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct Dest {
    name: *const c_char,
    instance: *const c_char,
    is_default: c_int,
    num_options: c_int,
    options: *mut OptionC,
}

#[repr(C)]
struct Media {
    name: [c_char; 128],
    width: c_int,
    length: c_int,
    bottom: c_int,
    left: c_int,
    right: c_int,
    top: c_int,
}

#[link(name = "cups")]
extern "C" {
    fn cupsGetDests(dests: *mut *mut Dest) -> c_int;
    fn cupsFreeDests(count: c_int, dest: *mut Dest);
    fn cupsGetNamedDest(http: *mut c_void, name: *const c_char, instance: *const c_char) -> *mut Dest;
    fn cupsGetOption(name: *const c_char, count: c_int, options: *mut OptionC) -> *const c_char;
    fn cupsCopyDestInfo(http: *mut c_void, dest: *mut Dest) -> *mut c_void;
    fn cupsFreeDestInfo(info: *mut c_void);
    fn cupsFindDestDefault(http: *mut c_void, dest: *mut Dest, info: *mut c_void, option: *const c_char) -> *mut c_void;
    fn ippGetString(attr: *mut c_void, index: c_int, language: *mut *const c_char) -> *const c_char;
    fn cupsGetDestMediaDefault(http: *mut c_void, dest: *mut Dest, info: *mut c_void, flags: u32, size: *mut Media) -> c_int;
    fn cupsGetDestMediaByName(http: *mut c_void, dest: *mut Dest, info: *mut c_void, media: *const c_char, flags: u32, size: *mut Media) -> c_int;
    fn cupsPrintFile(name: *const c_char, file: *const c_char, title: *const c_char, count: c_int, options: *mut OptionC) -> c_int;
    fn cupsLastErrorString() -> *const c_char;
}

struct Dests(c_int, *mut Dest);
impl Drop for Dests {
    fn drop(&mut self) {
        unsafe { cupsFreeDests(self.0, self.1) };
    }
}

fn owned(value: *const c_char) -> Option<String> {
    if value.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned())
    }
}

fn last_error() -> String {
    owned(unsafe { cupsLastErrorString() }).unwrap_or_else(|| "CUPS".to_string())
}

pub fn list_printers() -> (Vec<String>, Option<String>) {
    let mut ptr = null_mut();
    let count = unsafe { cupsGetDests(&mut ptr) };
    if count <= 0 || ptr.is_null() {
        return (Vec::new(), None);
    }
    let dests = Dests(count, ptr);
    let mut printers = Vec::new();
    let mut default = None;
    for dest in unsafe { std::slice::from_raw_parts(dests.1 as *const Dest, count as usize) } {
        if let Some(mut name) = owned(dest.name) {
            if let Some(instance) = owned(dest.instance) {
                name = format!("{name}/{instance}");
            }
            if dest.is_default != 0 {
                default = Some(name.clone());
            }
            printers.push(name);
        }
    }
    printers.sort();
    (printers, default)
}

fn named(name: &str) -> Result<Dests, String> {
    let (queue, instance) = name.split_once('/').unwrap_or((name, ""));
    let err = || t("Nome della stampante non valido.").to_string();
    let queue = CString::new(queue).map_err(|_| err())?;
    let instance = CString::new(instance).map_err(|_| err())?;
    let ptr = unsafe {
        cupsGetNamedDest(null_mut(), queue.as_ptr(), if instance.as_bytes().is_empty() { null() } else { instance.as_ptr() })
    };
    if ptr.is_null() { Err(last_error()) } else { Ok(Dests(1, ptr)) }
}

fn option(dest: &Dest, key: &CStr) -> *const c_char {
    unsafe { cupsGetOption(key.as_ptr(), dest.num_options, dest.options) }
}

fn first_string(attr: *mut c_void) -> *const c_char {
    if attr.is_null() {
        null()
    } else {
        unsafe { ippGetString(attr, 0, null_mut()) }
    }
}

pub fn capabilities(name: &str) -> Result<(Option<Paper>, Option<ColorMode>), String> {
    let dest = named(name)?;
    let info = unsafe { cupsCopyDestInfo(null_mut(), dest.1) };
    if info.is_null() {
        return Err(last_error());
    }
    let mut size = Media { name: [0; 128], width: 0, length: 0, bottom: 0, left: 0, right: 0, top: 0 };
    let (have_media, color) = unsafe {
        let user_media = option(&*dest.1, c"media");
        let default_media = cupsFindDestDefault(null_mut(), dest.1, info, c"media".as_ptr());
        let selected_media = if user_media.is_null() { first_string(default_media) } else { user_media };
        let have_media = (!selected_media.is_null()
            && cupsGetDestMediaByName(null_mut(), dest.1, info, selected_media, 4, &mut size) != 0)
            || cupsGetDestMediaDefault(null_mut(), dest.1, info, 0, &mut size) != 0;
        let attr = cupsFindDestDefault(null_mut(), dest.1, info, c"print-color-mode".as_ptr());
        let color = decode_color(option(&*dest.1, c"print-color-mode"))
            .or_else(|| decode_color(option(&*dest.1, c"ColorModel")))
            .or_else(|| decode_color(first_string(attr)));
        cupsFreeDestInfo(info);
        (have_media, color)
    };
    let paper = have_media.then(|| Paper::from_cups(size.width, size.length, [size.left, size.top, size.right, size.bottom])).flatten();
    Ok((paper, color))
}

fn decode_color(raw: *const c_char) -> Option<ColorMode> {
    match owned(raw)?.to_ascii_lowercase().as_str() {
        "color" | "rgb" | "cmyk" | "srgb" => Some(ColorMode::Color),
        "monochrome" | "bi-level" | "process-monochrome" | "gray" | "grayscale" | "black" => Some(ColorMode::Gray),
        "auto" | "auto-monochrome" => Some(ColorMode::Auto),
        _ => None,
    }
}

pub fn submit(name: &str, file: &Path, color: ColorMode, duplex: Duplex) -> Result<(), String> {
    let dest = named(name)?;
    let queue = unsafe { &*dest.1 };
    let path = CString::new(file.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let options = job_options(color, duplex);
    // Solo impostazioni valide per il lavoro, non gli attributi di stato restituiti insieme alla coda.
    // "sides" è escluso: lo decide la scelta del fronte retro, non la coda.
    let mut data: Vec<OptionC> = [c"media", c"media-source", c"media-type", c"PageSize", c"InputSlot", c"MediaType", c"print-quality", c"printer-resolution"]
        .into_iter().filter_map(|key| {
            let value = option(queue, key);
            (!value.is_null()).then_some(OptionC { name: key.as_ptr(), value })
        }).collect();
    data.extend(options.into_iter().map(|(name, value)| OptionC { name: name.as_ptr(), value: value.as_ptr() }));
    let id = unsafe { cupsPrintFile(queue.name, path.as_ptr(), c"Visualizzatore Immagini CP".as_ptr(), data.len() as c_int, data.as_mut_ptr()) };
    if id > 0 { Ok(()) } else { Err(last_error()) }
}

fn job_options(color: ColorMode, duplex: Duplex) -> [(&'static CStr, &'static CStr); 8] {
    [
        (c"print-scaling", c"none"),
        (c"number-up", c"1"),
        (c"copies", c"1"),
        (c"orientation-requested", c"3"),
        (c"page-set", c"all"),
        (c"job-sheets", c"none"),
        (c"print-color-mode", match color {
            ColorMode::Auto => c"auto",
            ColorMode::Color => c"color",
            ColorMode::Gray => c"monochrome",
        }),
        (c"sides", match duplex {
            Duplex::Off => c"one-sided",
            Duplex::LongEdge => c"two-sided-long-edge",
            Duplex::ShortEdge => c"two-sided-short-edge",
        }),
    ]
}

pub fn open_preferences() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let child = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.Print-Scan-Settings.extension").spawn();
    #[cfg(target_os = "linux")]
    let child = std::process::Command::new("system-config-printer").spawn().or_else(|_| {
        std::process::Command::new("xdg-open").arg("http://localhost:631/printers/").spawn()
    });
    let mut child = child.map_err(|e| fill(t("Impossibile aprire le preferenze di stampa: {}"), &[e.to_string()]))?;
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cups_does_not_reapply_the_viewers_layout() {
        let opts = job_options(ColorMode::Gray, Duplex::Off);
        for opt in [
            (c"copies", c"1"),
            (c"number-up", c"1"),
            (c"print-scaling", c"none"),
            (c"print-color-mode", c"monochrome"),
            (c"sides", c"one-sided"),
        ] {
            assert!(opts.contains(&opt));
        }
        assert_eq!(decode_color(c"Gray".as_ptr()), Some(ColorMode::Gray));
        assert_eq!(decode_color(c"RGB".as_ptr()), Some(ColorMode::Color));
    }

    #[test]
    fn duplex_maps_to_cups_sides() {
        let sides = |d: Duplex| {
            job_options(ColorMode::Auto, d).into_iter().find(|(k, _)| *k == c"sides").map(|(_, v)| v)
        };
        assert_eq!(sides(Duplex::Off), Some(c"one-sided"));
        assert_eq!(sides(Duplex::LongEdge), Some(c"two-sided-long-edge"));
        assert_eq!(sides(Duplex::ShortEdge), Some(c"two-sided-short-edge"));
    }
}
