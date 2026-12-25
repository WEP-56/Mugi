//! Windows OLE bridge. GPUI registers a files-only target on the top-level
//! HWND. Replace that target for Ternlet's chrome only. WebView2 owns the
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
    UI::Shell::CFSTR_INETURLW,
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
fn read_offer(data: &IDataObject) -> Option<String> {
    let url = unsafe { RegisterClipboardFormatW(CFSTR_INETURLW) } as u16;
    for id in [CF_HDROP.0, url, CF_UNICODETEXT.0] {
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
            return None;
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
        let text = unsafe {
            let src = std::slice::from_raw_parts(ptr, (bytes / 2).min(MAX_UNITS + 1));
            let value = src
                .iter()
                .position(|v| *v == 0)
                .and_then(|len| String::from_utf16(&src[..len]).ok());
            let _ = GlobalUnlock(handle);
            value
        }?;
        return crate::drag::link(&text);
    }
    None
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    layout: Rc<RefCell<Layout>>,
    tx: Sender<External>,
    data: RefCell<Option<String>>,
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
            let zone = layout.target(pos)?;
            let operation = if offered.contains(DROPEFFECT_COPY) {
                DROPEFFECT_COPY
            } else if offered.contains(DROPEFFECT_LINK) {
                DROPEFFECT_LINK
            } else {
                return None;
            };
            let event = if drop {
                External::Commit(layout.space.clone(), zone, data.clone())
            } else {
                External::Over(zone)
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
        self.data.replace(obj.as_ref().and_then(read_offer));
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
