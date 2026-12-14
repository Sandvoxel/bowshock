//! Cross-window OS clipboard for rocket part/stack fragments (`org.bowshock.fragment` on macOS/Windows,
//! `application/x-bowshock-fragment` on Linux) paired with a short plain-text summary (`Bowshock: <name>`).

use bowshock_model::{AssemblyDef, AssemblyError, AssemblyId, FormatError, Fragment, FragmentKind, PartId, Rocket};

/// Custom clipboard UTI (macOS) and registered format name (Windows).
pub const FRAGMENT_UTI: &str = "org.bowshock.fragment";
/// Custom clipboard MIME type on Linux (Wayland / X11).
pub const FRAGMENT_MIME: &str = "application/x-bowshock-fragment";

/// Short plain-text summary written beside the binary fragment so pasting into text apps never dumps raw data.
pub fn summary_for(name: &str) -> String {
    format!("Bowshock: {name}")
}

/// Human-readable label for a copied fragment.
pub fn fragment_name(fragment: &Fragment) -> String {
    match fragment.kind() {
        FragmentKind::Stack => match fragment.parts() {
            [only] => only.display_name(),
            many => format!("{} parts", many.len()),
        },
        FragmentKind::Surface => match fragment.radials() {
            [only] => only.display_name(),
            many => format!("{} parts", many.len()),
        },
        FragmentKind::Internal => match fragment.internals() {
            [only] => only.display_name(),
            many => format!("{} parts", many.len()),
        },
    }
}

/// Extracts `ids` from `rocket` and encodes them into the clipboard binary format (CBOR container with carried materials).
/// Returns `(bytes, display_name)`.
pub fn encode_fragment(rocket: &Rocket, ids: &[PartId], name_override: Option<&str>) -> Result<(Vec<u8>, String), AssemblyError> {
    let fragment = rocket.extract_fragment(ids)?;
    let name = name_override.filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| fragment_name(&fragment));
    let def = AssemblyDef { identity: AssemblyId::random(), version: 1, name: name.clone(), fragment, vendor: None, description: String::new() };
    Ok((def.to_bytes(), name))
}

/// Decodes and validates a clipboard fragment payload (also registering any carried custom materials).
pub fn decode_fragment(bytes: &[u8]) -> Result<AssemblyDef, FormatError> {
    AssemblyDef::from_bytes(bytes)
}

/// Writes `bytes` under the custom fragment type and `summary` as plain text.
pub fn write_fragment(bytes: &[u8], summary: &str) -> Result<(), String> {
    backend::write_fragment(bytes, summary)
}

/// Reads the custom fragment bytes from the clipboard, if present.
pub fn read_fragment() -> Option<Vec<u8>> {
    backend::read_fragment()
}

/// Cheap check for whether a Bowshock fragment may be pasted (never spawns a subprocess).
pub fn has_fragment() -> bool {
    backend::has_fragment()
}

/// Clears the in-process test clipboard on the current thread.
#[cfg(any(test, feature = "test-support"))]
pub fn clear_test_clipboard() {
    backend::clear();
}

/// Returns the plain-text summary last written to the in-process test clipboard on the current thread.
#[cfg(any(test, feature = "test-support"))]
pub fn read_test_summary() -> Option<String> {
    backend::read_summary()
}

/// Test backend: thread-local in-process cache so unit tests never touch the developer's OS clipboard or race across threads.
#[cfg(any(test, feature = "test-support"))]
mod backend {
    use std::cell::RefCell;

    thread_local! {
        static CACHE: RefCell<Option<(Vec<u8>, String)>> = const { RefCell::new(None) };
    }

    pub fn write_fragment(bytes: &[u8], summary: &str) -> Result<(), String> {
        CACHE.with(|c| *c.borrow_mut() = Some((bytes.to_vec(), summary.to_string())));
        Ok(())
    }

    pub fn read_fragment() -> Option<Vec<u8>> {
        CACHE.with(|c| c.borrow().as_ref().map(|(b, _)| b.clone()))
    }

    pub fn has_fragment() -> bool {
        CACHE.with(|c| c.borrow().is_some())
    }

    pub fn clear() {
        CACHE.with(|c| *c.borrow_mut() = None);
    }

    pub fn read_summary() -> Option<String> {
        CACHE.with(|c| c.borrow().as_ref().map(|(_, s)| s.clone()))
    }
}

/// macOS `NSPasteboard` helpers (also compiled under `#[cfg(test)]` for isolated unique-pasteboard verification).
#[cfg(all(target_os = "macos", any(test, not(feature = "test-support"))))]
mod macos_pb {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardItem};
    use objc2_foundation::{NSArray, NSData, NSString};

    use super::FRAGMENT_UTI;

    const PLAIN_TEXT_UTI: &str = "public.utf8-plain-text";

    pub(super) fn write_to(pb: &NSPasteboard, bytes: &[u8], summary: &str) -> Result<(), String> {
        let item = NSPasteboardItem::new();
        let frag_type = NSString::from_str(FRAGMENT_UTI);
        let data = NSData::with_bytes(bytes);
        if !item.setData_forType(&data, &frag_type) {
            return Err("failed to attach fragment data to pasteboard item".into());
        }
        let text_type = NSString::from_str(PLAIN_TEXT_UTI);
        let text = NSString::from_str(summary);
        if !item.setString_forType(&text, &text_type) {
            return Err("failed to attach summary text to pasteboard item".into());
        }
        pb.clearContents();
        let objs = NSArray::from_slice(&[ProtocolObject::from_ref(&*item)]);
        if !pb.writeObjects(&objs) {
            return Err("failed to write fragment to macOS pasteboard".into());
        }
        Ok(())
    }

    pub(super) fn read_from(pb: &NSPasteboard) -> Option<Vec<u8>> {
        let frag_type = NSString::from_str(FRAGMENT_UTI);
        let data = pb.dataForType(&frag_type)?;
        Some(data.to_vec())
    }

    pub(super) fn has_on(pb: &NSPasteboard) -> bool {
        let types = NSArray::from_retained_slice(&[NSString::from_str(FRAGMENT_UTI)]);
        pb.availableTypeFromArray(&types).is_some()
    }

    #[cfg(test)]
    pub(super) fn read_text_from(pb: &NSPasteboard) -> Option<String> {
        let text_type = NSString::from_str(PLAIN_TEXT_UTI);
        pb.stringForType(&text_type).map(|s| s.to_string())
    }
}

/// Real OS clipboard backend (macOS).
#[cfg(all(not(any(test, feature = "test-support")), target_os = "macos"))]
mod backend {
    use objc2_app_kit::NSPasteboard;

    use super::macos_pb;

    pub fn write_fragment(bytes: &[u8], summary: &str) -> Result<(), String> {
        macos_pb::write_to(&NSPasteboard::generalPasteboard(), bytes, summary)
    }

    pub fn read_fragment() -> Option<Vec<u8>> {
        macos_pb::read_from(&NSPasteboard::generalPasteboard())
    }

    pub fn has_fragment() -> bool {
        macos_pb::has_on(&NSPasteboard::generalPasteboard())
    }
}

/// Real OS clipboard backend (Windows, zero-dep Win32 FFI).
#[cfg(all(not(any(test, feature = "test-support")), target_os = "windows"))]
mod backend {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use super::FRAGMENT_UTI;

    const GMEM_MOVEABLE: u32 = 0x0002;
    const CF_UNICODETEXT: u32 = 13;

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClipboardFormatW(format: *const u16) -> u32;
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }

    struct OpenGuard;
    impl Drop for OpenGuard {
        fn drop(&mut self) {
            // SAFETY: paired with a successful `OpenClipboard`.
            unsafe {
                CloseClipboard();
            }
        }
    }

    fn format_id() -> Result<u32, String> {
        let wide: Vec<u16> = FRAGMENT_UTI.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is NUL-terminated UTF-16.
        let id = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
        if id == 0 {
            Err("RegisterClipboardFormatW failed".into())
        } else {
            Ok(id)
        }
    }

    unsafe fn alloc_global(bytes: &[u8]) -> Result<*mut c_void, String> {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if h.is_null() {
            return Err("GlobalAlloc failed".into());
        }
        let ptr = GlobalLock(h);
        if ptr.is_null() {
            GlobalFree(h);
            return Err("GlobalLock failed".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
        GlobalUnlock(h);
        Ok(h)
    }

    pub fn write_fragment(bytes: &[u8], summary: &str) -> Result<(), String> {
        let fmt = format_id()?;
        let utf16: Vec<u8> = summary.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_ne_bytes).collect();
        // SAFETY: Win32 clipboard calls guarded by `OpenGuard`; ownership transfers to OS on non-null `SetClipboardData`.
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return Err("OpenClipboard failed".into());
            }
            let _guard = OpenGuard;
            if EmptyClipboard() == 0 {
                return Err("EmptyClipboard failed".into());
            }
            let frag_mem = alloc_global(bytes)?;
            if SetClipboardData(fmt, frag_mem).is_null() {
                GlobalFree(frag_mem);
                return Err("SetClipboardData (fragment) failed".into());
            }
            let text_mem = alloc_global(&utf16)?;
            if SetClipboardData(CF_UNICODETEXT, text_mem).is_null() {
                GlobalFree(text_mem);
                return Err("SetClipboardData (summary) failed".into());
            }
        }
        Ok(())
    }

    pub fn read_fragment() -> Option<Vec<u8>> {
        let fmt = format_id().ok()?;
        // SAFETY: clipboard memory is locked while copied and unlocked before closing.
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return None;
            }
            let _guard = OpenGuard;
            let h = GetClipboardData(fmt);
            if h.is_null() {
                return None;
            }
            let size = GlobalSize(h);
            if size == 0 {
                return None;
            }
            let ptr = GlobalLock(h);
            if ptr.is_null() {
                return None;
            }
            let out = std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec();
            GlobalUnlock(h);
            Some(out)
        }
    }

    pub fn has_fragment() -> bool {
        format_id().is_ok_and(|fmt| unsafe { IsClipboardFormatAvailable(fmt) != 0 })
    }
}

/// Real OS clipboard backend (Linux / Unix: `wl-copy`/`wl-paste`, fallback `xclip`, fallback in-process cache).
#[cfg(all(not(any(test, feature = "test-support")), not(any(target_os = "macos", target_os = "windows"))))]
mod backend {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::Mutex;

    use super::FRAGMENT_MIME;

    static FALLBACK: Mutex<Option<Vec<u8>>> = Mutex::new(None);

    fn run_write(program: &str, args: &[&str], bytes: &[u8]) -> Result<bool, std::io::Error> {
        let mut child = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(bytes)?;
        }
        Ok(child.wait()?.success())
    }

    fn run_read(program: &str, args: &[&str]) -> Result<Option<Vec<u8>>, std::io::Error> {
        let out = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output()?;
        Ok(out.status.success().then_some(out.stdout))
    }

    pub fn write_fragment(bytes: &[u8], _summary: &str) -> Result<(), String> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let tools: &[(&str, &[&str])] = if wayland {
            &[("wl-copy", &["--type", FRAGMENT_MIME]), ("xclip", &["-selection", "clipboard", "-t", FRAGMENT_MIME, "-i"])]
        } else {
            &[("xclip", &["-selection", "clipboard", "-t", FRAGMENT_MIME, "-i"]), ("wl-copy", &["--type", FRAGMENT_MIME])]
        };
        for &(prog, args) in tools {
            if matches!(run_write(prog, args, bytes), Ok(true)) {
                if let Ok(mut guard) = FALLBACK.lock() {
                    *guard = None;
                }
                return Ok(());
            }
        }
        // Headless fallback when neither Wayland nor X11 clipboard utility is available.
        if let Ok(mut guard) = FALLBACK.lock() {
            *guard = Some(bytes.to_vec());
            Ok(())
        } else {
            Err("clipboard fallback mutex poisoned".into())
        }
    }

    pub fn read_fragment() -> Option<Vec<u8>> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let tools: &[(&str, &[&str])] = if wayland {
            &[("wl-paste", &["--no-newline", "--type", FRAGMENT_MIME]), ("xclip", &["-selection", "clipboard", "-t", FRAGMENT_MIME, "-o"])]
        } else {
            &[("xclip", &["-selection", "clipboard", "-t", FRAGMENT_MIME, "-o"]), ("wl-paste", &["--no-newline", "--type", FRAGMENT_MIME])]
        };
        let mut any_tool = false;
        for &(prog, args) in tools {
            match run_read(prog, args) {
                Ok(Some(bytes)) if !bytes.is_empty() => return Some(bytes),
                Ok(_) => any_tool = true,
                Err(_) => {}
            }
        }
        if any_tool {
            None
        } else {
            FALLBACK.lock().ok().and_then(|g| g.clone())
        }
    }

    pub fn has_fragment() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{Bulkhead, InternalKind, NoseShape, PartKind, RadialKind};

    fn sample_rocket() -> (Rocket, PartId, PartId, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.set_name(tube, Some("Fin can".into()));
        let fins =
            r.attach_radial(tube, 0.35, 0.0, 3, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.06, span: 0.07, sweep: 0.04, thickness: 0.003 }).unwrap();
        let mount = r
            .attach_internal(tube, 0.25, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let bulkhead = r.attach_internal(tube, 0.05, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        (r, tube, fins, mount, bulkhead)
    }

    #[test]
    fn round_trip_axial_radial_and_internal_fragments() {
        clear_test_clipboard();
        assert!(!has_fragment());
        let (r, tube, fins, mount, _) = sample_rocket();

        // Axial part carries its fins and internals.
        let (bytes, name) = encode_fragment(&r, &[tube], None).unwrap();
        assert_eq!(name, "Fin can");
        write_fragment(&bytes, &summary_for(&name)).unwrap();
        assert!(has_fragment());
        assert_eq!(read_test_summary().as_deref(), Some("Bowshock: Fin can"));
        let decoded = decode_fragment(&read_fragment().unwrap()).unwrap();
        assert_eq!(decoded.name, "Fin can");
        assert_eq!(decoded.kind(), FragmentKind::Stack);
        assert_eq!((decoded.fragment.parts().len(), decoded.fragment.radials().len(), decoded.fragment.internals().len()), (1, 1, 2));

        // Radial part round-trip.
        let (bytes, name) = encode_fragment(&r, &[fins], None).unwrap();
        write_fragment(&bytes, &summary_for(&name)).unwrap();
        let decoded = decode_fragment(&read_fragment().unwrap()).unwrap();
        assert_eq!(decoded.kind(), FragmentKind::Surface);
        assert_eq!(decoded.fragment.radials().len(), 1);
        assert_eq!(decoded.fragment.radials()[0].count, 3);

        // Internal part round-trip.
        let (bytes, name) = encode_fragment(&r, &[mount], None).unwrap();
        write_fragment(&bytes, &summary_for(&name)).unwrap();
        let decoded = decode_fragment(&read_fragment().unwrap()).unwrap();
        assert_eq!(decoded.kind(), FragmentKind::Internal);
        assert_eq!(decoded.fragment.internals().len(), 1);
        assert!(decoded.fragment.internals()[0].kind.is_motor_mount());

        clear_test_clipboard();
        assert!(!has_fragment());
    }

    #[test]
    fn invalid_payload_is_rejected() {
        assert!(decode_fragment(b"not a bowshock fragment").is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_unique_pasteboard_writes_custom_uti_and_plain_text_summary() {
        use objc2_app_kit::NSPasteboard;

        let pb = NSPasteboard::pasteboardWithUniqueName();
        let payload = b"BOWSHASM-test-payload";
        let summary = summary_for("Booster tube");
        macos_pb::write_to(&pb, payload, &summary).expect("write to isolated pasteboard");
        assert!(macos_pb::has_on(&pb));
        assert_eq!(macos_pb::read_from(&pb).as_deref(), Some(payload.as_slice()));
        assert_eq!(macos_pb::read_text_from(&pb).as_deref(), Some("Bowshock: Booster tube"));
        pb.clearContents();
    }
}
