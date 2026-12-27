//! Windows OLE bridge. GPUI registers a files-only target on the top-level
//! HWND. Replace that target for Mugi's chrome only. WebView2 owns the
//! page's drop targets. Never invoke GPUI from a COM callback or borrow the
//! view across DoDragDrop's nested message loop.
// Adapted from Ternlet, MIT, see docs/LICENSE-ternlet.txt.
use crate::drag::{External, Layout};
use async_channel::Sender;
use std::{cell::RefCell, rc::Rc};
use windows::Win32::{
    Foundation::{HWND, POINT, POINTL, S_OK},
    Graphics::Gdi::ScreenToClient,
    System::{
        Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL},
        DataExchange::RegisterClipboardFormatW,
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        Ole::{
            CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
            DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
            RevokeDragDrop,
        },
        SystemServices::MODIFIERKEYS_FLAGS,
    },
    UI::Shell::{CFSTR_INETURLW, DragQueryFileW, HDROP},
};
use windows::core::{Ref, Result, implement};
const MAX_UNITS: usize = 32768;
fn format(id: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: id,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

struct Medium(STGMEDIUM);
impl Drop for Medium {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(&mut self.0) }
    }
}

// Query one supported format at a time. Never interpret HTML or virtual
// file streams, and do not fall back to a filename or link caption if the
// source offered a file or a URL that failed validation.
enum Offer {
    Link(String),
    File(String),
}

fn read_offer(data: &IDataObject) -> Option<Offer> {
    let url = unsafe { RegisterClipboardFormatW(CFSTR_INETURLW) } as u16;
    let moz = unsafe { RegisterClipboardFormatW(windows::core::w!("text/x-moz-url")) } as u16;
    let uri = unsafe { RegisterClipboardFormatW(windows::core::w!("text/uri-list")) } as u16;
    let ansi =
        unsafe { RegisterClipboardFormatW(windows::core::w!("UniformResourceLocator")) } as u16;
    for id in [CF_HDROP.0, url, moz, uri, CF_UNICODETEXT.0, ansi] {
        let fmt = format(id);
        if id == 0 || unsafe { data.QueryGetData(&fmt) } != S_OK {
            continue;
        }
        let medium = Medium(unsafe { data.GetData(&fmt) }.ok()?);
        if medium.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return None;
        }
        let handle = unsafe { medium.0.u.hGlobal };
        if handle.is_invalid() {
            return None;
        }
        if id == CF_HDROP.0 {
            let drop = HDROP(handle.0);
            if unsafe { DragQueryFileW(drop, u32::MAX, None) } != 1 {
                return None;
            }
            let len = unsafe { DragQueryFileW(drop, 0, None) } as usize;
            if !(1..MAX_UNITS).contains(&len) {
                return None;
            }
            let mut buf = vec![0; len + 1];
            if unsafe { DragQueryFileW(drop, 0, Some(&mut buf)) } as usize != len {
                return None;
            }
            let path = String::from_utf16(&buf[..len]).ok()?;
            return crate::commands::local_url(std::path::Path::new(&path)).map(Offer::File);
        }

        let bytes = unsafe { GlobalSize(handle) };
        if bytes < 2 {
            return None;
        }
        let ptr = unsafe { GlobalLock(handle) } as *const u16;
        if ptr.is_null() {
            return None;
        }
        // HGLOBAL may be padded. Stop at the first UTF-16 terminator,
        // never scanning beyond the allocation or our input budget.
        let value = unsafe {
            let src = std::slice::from_raw_parts(ptr.cast::<u8>(), bytes.min((MAX_UNITS + 1) * 2));
            let value = decode(src, id == uri || id == ansi, id == moz);
            let _ = GlobalUnlock(handle);
            value
        }?;
        return crate::drag::link(&value).map(Offer::Link);
    }
    None
}

fn decode(bytes: &[u8], utf8: bool, moz: bool) -> Option<String> {
    if utf8 {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        return (end <= MAX_UNITS)
            .then(|| std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned))?;
    }
    let mut units = Vec::new();
    for pair in bytes.chunks_exact(2).take(MAX_UNITS + 1) {
        let code = u16::from_le_bytes([pair[0], pair[1]]);
        if code == 0 || moz && code == 10 {
            return String::from_utf16(&units).ok();
        }
        units.push(code);
    }
    None
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    layout: Rc<RefCell<Layout>>,
    tx: Sender<External>,
    data: RefCell<Option<(String, Offer)>>,
}

impl Target {
    fn process(&self, pt: &POINTL, effect: *mut DROPEFFECT, drop: bool) {
        if effect.is_null() {
            return;
        }
        let offered = unsafe { *effect };
        unsafe {
            *effect = DROPEFFECT_NONE;
        }
        let mut point = POINT { x: pt.x, y: pt.y };
        let mut notify = || {
            let data = self.data.borrow();
            let data = data.as_ref()?;
            if !unsafe { ScreenToClient(self.hwnd, &mut point) }.as_bool() {
                return None;
            }
            let layout = self.layout.try_borrow().ok()?;
            let pos = layout.logical(point.x, point.y);
            if data.0 != layout.space || layout.blocked {
                return None;
            }
            let zone = layout.external_target(pos);
            let operation = if offered.contains(DROPEFFECT_COPY) {
                DROPEFFECT_COPY
            } else if offered.contains(DROPEFFECT_LINK) {
                DROPEFFECT_LINK
            } else {
                return None;
            };
            // Files open in the browser or notebook. Never pass a local path to
            // the link drop code (bookmarks, favorites or replacing a URL).
            let event = if let Offer::File(url) = &data.1 {
                if !layout.note_drop && crate::system_browser::notebook::valid_launch(url) {
                    return None;
                }
                if !drop {
                    unsafe {
                        *effect = operation;
                    }
                    return Some(());
                }
                External::File(data.0.clone(), url.clone())
            } else if drop {
                let Offer::Link(link) = &data.1 else {
                    return None;
                };
                External::Commit(data.0.clone(), zone?, link.clone())
            } else {
                self.tx.try_send(External::Over(data.0.clone(), pos)).ok()?;
                // Keep tracking a valid link over the hidden edge and between rows,
                // but only advertise a successful drop over an actual destination.
                if zone.is_some() {
                    unsafe {
                        *effect = operation;
                    }
                }
                return Some(());
            };
            self.tx.try_send(event).ok()?;
            unsafe {
                *effect = operation;
            }
            Some(())
        };
        if notify().is_none() {
            let _ = self.tx.try_send(External::Leave);
        }
        if drop {
            self.data.replace(None);
        }
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        obj: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let offer = obj.as_ref().and_then(read_offer).and_then(|url| {
            let layout = self.layout.try_borrow().ok()?;
            (!layout.blocked).then(|| (layout.space.clone(), url))
        });
        self.data.replace(offer);
        self.process(pt, effect, false);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.process(pt, effect, false);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.data.replace(None);
        let _ = self.tx.try_send(External::Leave);
        Ok(())
    }
    fn Drop(
        &self,
        _: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        // Use exactly the immutable, validated payload shown on DragEnter.
        self.process(pt, effect, true);
        Ok(())
    }
}

pub(super) fn register(
    hwnd: HWND,
    layout: Rc<RefCell<Layout>>,
    tx: Sender<External>,
) -> Result<()> {
    let target: IDropTarget = Target {
        hwnd,
        layout,
        tx,
        data: RefCell::new(None),
    }
    .into();
    unsafe {
        // GPUI revokes the registered target on window destruction.
        let _ = RevokeDragDrop(hwnd);
        RegisterDragDrop(hwnd, &target)
    }
}

#[test]
fn native_formats_respect_terminators_and_reject_multiple_links() {
    let wide = |s: &str| {
        s.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        decode(&wide("https://example.org/雪\nTitle"), false, true).as_deref(),
        Some("https://example.org/雪")
    );
    assert!(decode(&wide("unterminated"), false, false).is_none());
    assert_eq!(
        decode(&wide("https://example.org/\0padding"), false, false).as_deref(),
        Some("https://example.org/")
    );
    let many = decode(b"https://a.test/\r\nhttps://b.test/", true, false).unwrap();
    assert!(crate::drag::link(&many).is_none());
    assert!(decode(&[0xff, 0], true, false).is_none());
}
