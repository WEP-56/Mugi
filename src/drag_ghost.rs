use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, w},
};

// A GPUI overlay cannot paint above WebView2 child HWNDs or outside the frame.
pub struct Ghost(HWND);
impl Ghost {
    pub fn new(title: &str, scale: f32) -> Option<Self> {
        unsafe {
            let width = (222. * scale) as i32;
            let height = (34. * scale) as i32;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST,
                w!("STATIC"),
                &HSTRING::from(title),
                WS_POPUP,
                0,
                0,
                width,
                height,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            let ghost = Self(hwnd);
            SetWindowSubclass(hwnd, Some(paint), 1, 0).ok().ok()?;
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 236, LWA_ALPHA).ok()?;
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, height / 2, height / 2);
            if SetWindowRgn(hwnd, Some(region), false) == 0 {
                let _ = DeleteObject(region.into());
            }
            ghost.follow();
            Some(ghost)
        }
    }
    pub fn follow(&self) {
        unsafe {
            let mut p = POINT::default();
            if GetCursorPos(&mut p).is_err() {
                return;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mut r = RECT::default();
            if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
                && GetClientRect(self.0, &mut r).is_ok()
            {
                let x = (p.x + 12)
                    .min(info.rcMonitor.right - r.right)
                    .max(info.rcMonitor.left);
                let y = if p.y + r.bottom + 22 > info.rcMonitor.bottom {
                    p.y - r.bottom - 14
                } else {
                    p.y + 22
                };
                let _ = SetWindowPos(
                    self.0,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}
impl Drop for Ghost {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

unsafe extern "system" fn paint(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg != WM_PAINT {
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        let brush = CreateSolidBrush(COLORREF(0x3a3636));
        FillRect(dc, &r, brush);
        let _ = DeleteObject(brush.into());
        let font = CreateFontW(
            -r.bottom * 14 / 34,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Microsoft YaHei UI"),
        );
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xffffff));
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf) as usize;
        r.left += r.bottom / 3;
        r.right -= r.left;
        DrawTextW(
            dc,
            &mut buf[..n],
            &mut r,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(hwnd, &ps);
        LRESULT(0)
    }
}
