//! Tiny premultiplied-alpha child windows smooth the binary HWND clip.
//! Page masks cover the outside of the arc, popup masks cover its inside.
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, POINT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    core::{Result, w},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Mask {
    pub rect: [i32; 4],
    pub radius: i32,
    pub rgb: [u8; 3],
    pub inside: bool,
}
#[derive(Default)]
pub struct Corners {
    windows: Vec<HWND>,
    paint: Option<(i32, [u8; 3], bool)>,
    rect: [i32; 4],
}

fn pixel(x: i32, y: i32, r: i32, rgb: [u8; 3], inside: bool) -> u32 {
    // Integrate the area outside the circle over this device pixel.
    let mut count = 0u32;
    for i in 0..8 {
        for j in 0..8 {
            let dx = (r - x) * 16 - 2 * i - 1;
            let dy = (r - y) * 16 - 2 * j - 1;
            count += u32::from(dx * dx + dy * dy > (16 * r).pow(2));
        }
    }
    if inside {
        count = 64 - count;
    }
    let alpha = (count * 255 + 32) / 64;
    let mul = |v: u8| (v as u32 * alpha + 127) / 255;
    u32::from_le_bytes([
        mul(rgb[2]) as u8,
        mul(rgb[1]) as u8,
        mul(rgb[0]) as u8,
        alpha as u8,
    ])
}

impl Corners {
    pub fn arrange(&mut self, parent: HWND, mask: Mask) -> Result<()> {
        let Mask {
            rect: [left, top, right, bottom],
            radius,
            rgb,
            inside,
        } = mask;
        let (w, h) = (right - left, bottom - top);
        let r = radius.min(w / 2).min(h / 2).clamp(0, 128);
        if r == 0 {
            *self = Self::default();
            return Ok(());
        }
        let repaint = self.paint != Some((r, rgb, inside));
        if !repaint && self.rect == mask.rect {
            return Ok(());
        }
        for (i, (x, y)) in [
            (left, top),
            (right - r, top),
            (left, bottom - r),
            (right - r, bottom - r),
        ]
        .into_iter()
        .enumerate()
        {
            if self.windows.len() == i {
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                        w!("STATIC"),
                        w!("Mugi Corner"),
                        WS_CHILD,
                        x,
                        y,
                        r,
                        r,
                        Some(parent),
                        None,
                        None,
                        None,
                    )?
                };
                self.windows.push(hwnd);
            }
            let hwnd = self.windows[i];
            if repaint {
                draw(hwnd, r, rgb, i, inside)?;
            }
            unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    x,
                    y,
                    r,
                    r,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )?;
            }
        }
        self.paint = Some((r, rgb, inside));
        self.rect = mask.rect;
        Ok(())
    }
}

impl Drop for Corners {
    fn drop(&mut self) {
        for hwnd in self.windows.drain(..) {
            unsafe {
                if IsWindow(Some(hwnd)).as_bool() {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }
}

fn draw(hwnd: HWND, r: i32, rgb: [u8; 3], index: usize, inside: bool) -> Result<()> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: r,
            biHeight: -r,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            let error = windows::core::Error::from_thread();
            let _ = DeleteObject(bitmap.into());
            return Err(error);
        }
        let old = SelectObject(dc, bitmap.into());
        for y in 0..r {
            for x in 0..r {
                let u = if index & 1 == 0 { x } else { r - 1 - x };
                let v = if index & 2 == 0 { y } else { r - 1 - y };
                bits.cast::<u32>()
                    .add((y * r + x) as usize)
                    .write(pixel(u, v, r, rgb, inside));
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let result = UpdateLayeredWindow(
            hwnd,
            None,
            None,
            Some(&SIZE { cx: r, cy: r }),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_is_smooth_symmetric_and_premultiplied() {
        for r in [9, 11, 14, 17, 22, 33] {
            let at = |x, y| pixel(x, y, r, [255, 128, 0], false);
            assert_eq!(at(0, 0), 0xffff8000);
            assert_eq!(at(r - 1, r - 1), 0);
            let mut partial = 0;
            for x in 0..r {
                for y in 0..r {
                    let p = at(x, y);
                    let sum = (p >> 24) + (pixel(x, y, r, [255; 3], true) >> 24);
                    assert!((255..=256).contains(&sum));
                    assert_eq!(p, at(y, x));
                    let [b, g, red, a] = p.to_le_bytes();
                    assert!(b == 0 && g <= a && red == a);
                    if a > 0 && a < 255 {
                        partial += 1;
                    }
                }
            }
            assert!(partial >= r);
        }
    }
}
