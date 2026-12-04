//! Small native child of Explorer's taskbar. No WebView and no helper process.
use std::{
    cell::RefCell,
    sync::atomic::{AtomicI32, Ordering},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

const CLASS: PCWSTR = w!("RapooControlTaskbarBattery");
static BATTERY: AtomicI32 = AtomicI32::new(-1);
thread_local! { static PILL: RefCell<Option<Pill>> = const { RefCell::new(None) }; }
thread_local! { static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) }; }
thread_local! { static ICON: RefCell<Option<MouseIcon>> = const { RefCell::new(None) }; }

struct MouseIcon {
    size: u32,
    pixels: Vec<u8>,
}
fn rasterize_mouse(size: u32) -> Result<MouseIcon, String> {
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../../assets/mouse-status.svg"),
        &resvg::usvg::Options::default(),
    )
    .map_err(|error| error.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).ok_or("无法创建鼠标图标")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(
            size as f32 / tree.size().width(),
            size as f32 / tree.size().height(),
        ),
        &mut pixmap.as_mut(),
    );
    // Composite premultiplied RGBA onto the pill background; GDI expects BGRA.
    let mut pixels = pixmap.take();
    for pixel in pixels.chunks_exact_mut(4) {
        let [r, g, b, alpha] = [pixel[0], pixel[1], pixel[2], pixel[3]];
        let blend = |value: u8, background: u16| {
            (u16::from(value) + (background * (255 - u16::from(alpha)) + 127) / 255).min(255) as u8
        };
        pixel.copy_from_slice(&[blend(b, 250), blend(g, 246), blend(r, 242), 255]);
    }
    Ok(MouseIcon { size, pixels })
}

unsafe fn draw_mouse(dc: HDC, x: i32, y: i32, size: u32) {
    // SAFETY: The paint HDC is live on this GUI thread; cached pixels outlive
    // SetDIBitsToDevice and contain exactly size*size BGRA pixels.
    ICON.with(|icon| {
        let mut icon = icon.borrow_mut();
        if icon.as_ref().is_none_or(|icon| icon.size != size) {
            *icon = rasterize_mouse(size).ok();
        }
        if let Some(icon) = icon.as_ref() {
            let bitmap = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size as i32,
                    biHeight: -(size as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetDIBitsToDevice(
                dc,
                x,
                y,
                size,
                size,
                0,
                0,
                0,
                size,
                icon.pixels.as_ptr().cast(),
                &bitmap,
                DIB_RGB_COLORS,
            );
        }
    });
}

/// Return a changed failure once, so a blocked Explorer operation cannot spam
/// notifications or grow a log every second. A successful refresh resets it.
pub fn refresh(enabled: bool, battery: Option<u8>) -> Option<String> {
    let error = update(enabled, battery).err().unwrap_or_default();
    LAST_ERROR.with(|last| {
        let mut last = last.borrow_mut();
        if *last == error {
            return None;
        }
        *last = error.clone();
        if error.is_empty() {
            None
        } else {
            Some(error)
        }
    })
}

struct Pill {
    window: HWND,
    parent: HWND,
    battery: i32,
}
impl Drop for Pill {
    fn drop(&mut self) {
        // SAFETY: The owned HWND stays on its creating GUI thread. Explorer may
        // already have destroyed it, hence the IsWindow guard before destroy.
        unsafe {
            if IsWindow(Some(self.window)).as_bool() {
                let _ = DestroyWindow(self.window);
            }
        }
    }
}
fn color(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: Windows invokes this static callback with message parameters for
    // a live GUI-thread window. Unhandled parameters pass unchanged to Windows.
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(window);
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wp, lp),
    }
}
unsafe fn paint(window: HWND) {
    // SAFETY: Called on WM_PAINT's GUI thread. The HDC lives from BeginPaint to
    // EndPaint; selected GDI objects are restored before deletion.
    let mut state = PAINTSTRUCT::default();
    let dc = BeginPaint(window, &mut state);
    if dc.is_invalid() {
        return;
    }
    let mut rect = RECT::default();
    let _ = GetClientRect(window, &mut rect);
    let height = rect.bottom.max(1);
    let width = rect.right.max(1);
    let black = CreateSolidBrush(COLORREF(0));
    FillRect(dc, &rect, black);
    let _ = DeleteObject(black.into());
    let background = CreateSolidBrush(color(242, 246, 250));
    let border = CreatePen(PS_SOLID, 1, color(208, 219, 230));
    let old_brush = SelectObject(dc, background.into());
    let old_pen = SelectObject(dc, border.into());
    let _ = RoundRect(dc, 1, 1, width - 1, height - 1, height - 2, height - 2);
    let x = width * 14 / 116;
    let mouse_width = height * 4 / 5;
    let y = (height - mouse_width) / 2;
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    let _ = DeleteObject(border.into());
    let _ = DeleteObject(background.into());
    draw_mouse(dc, x, y, mouse_width as u32);
    let font = CreateFontW(
        -(height * 15 / 30),
        0,
        0,
        0,
        600,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        w!("Segoe UI"),
    );
    let old_font = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    let battery = BATTERY.load(Ordering::Relaxed);
    SetTextColor(
        dc,
        if (0..=20).contains(&battery) {
            color(220, 64, 64)
        } else {
            color(30, 151, 91)
        },
    );
    let mut text: Vec<_> = battery_text(battery).encode_utf16().collect();
    let mut text_rect = RECT {
        left: x + mouse_width + 7,
        top: 0,
        right: width - 10,
        bottom: height,
    };
    DrawTextW(
        dc,
        &mut text,
        &mut text_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old_font);
    let _ = DeleteObject(font.into());
    let _ = EndPaint(window, &state);
}
fn battery_text(percent: i32) -> String {
    if (0..=100).contains(&percent) {
        format!("{percent}%")
    } else {
        "--%".into()
    }
}

unsafe fn create(parent: HWND) -> Result<Pill, String> {
    // SAFETY: The GUI-thread caller supplies a live taskbar/fixture parent.
    // Our static callback outlives its class; only our own window's styles and
    // parent change, never Explorer's. Pill owns and destroys the new HWND.
    let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance.into(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    // RegisterClass may report "already exists" when toggling the indicator.
    RegisterClassW(&class);
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        CLASS,
        w!("Rapoo Control · 鼠标电量"),
        WS_POPUP,
        0,
        0,
        116,
        30,
        None,
        None,
        Some(instance.into()),
        None,
    )
    .map_err(|e| e.to_string())?;
    let pill = Pill {
        window,
        parent,
        battery: -2,
    };
    SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_COLORKEY)
        .map_err(|e| e.to_string())?;
    // Initialize the layered surface as a top-level tool window, then attach
    // it as a child (also works in callers without a Windows-8 manifest).
    SetWindowLongPtrW(window, GWL_STYLE, WS_CHILD.0 as isize);
    let _ = SetParent(window, Some(parent));
    if GetParent(window).ok() != Some(parent) {
        return Err("无法将电量窗口附加到任务栏".into());
    }
    Ok(pill)
}

/// Call on the native GUI thread. Disabled means the window is destroyed.
pub fn update(enabled: bool, battery: Option<u8>) -> Result<(), String> {
    PILL.with(|state| unsafe {
        // SAFETY: Production calls run on Tauri's GUI thread; thread-local
        // ownership prevents HWND transfer. Explorer is only queried for parent
        // and geometry, and its current handle is re-resolved on every update.
        let mut state = state.borrow_mut();
        if !enabled {
            *state = None;
            return Ok(());
        }
        let parent = match FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            Ok(parent) => parent,
            Err(_) => {
                *state = None;
                return Ok(());
            }
        };
        if state
            .as_ref()
            .is_some_and(|p| !IsWindow(Some(p.window)).as_bool() || p.parent != parent)
        {
            *state = None;
        }
        if state.is_none() {
            *state = Some(create(parent)?);
        }
        let pill = state.as_mut().unwrap();
        let mut bar = RECT::default();
        GetClientRect(parent, &mut bar).map_err(|e| e.to_string())?;
        // Hide on vertical/hidden taskbars instead of covering application UI.
        if bar.right <= bar.bottom || bar.bottom < 20 || !IsWindowVisible(parent).as_bool() {
            let _ = ShowWindow(pill.window, SW_HIDE);
            return Ok(());
        }
        let height = (bar.bottom - 12).clamp(22, 40);
        let width = height * 116 / 30;
        let mut anchor = bar.right - 180;
        if let Ok(tray) = FindWindowExW(Some(parent), None, w!("TrayNotifyWnd"), PCWSTR::null()) {
            let mut r = RECT::default();
            if GetWindowRect(tray, &mut r).is_ok() {
                let mut point = windows::Win32::Foundation::POINT {
                    x: r.left,
                    y: r.top,
                };
                if ScreenToClient(parent, &mut point).as_bool() {
                    anchor = point.x;
                }
            }
        }
        if anchor < width + 10 {
            let _ = ShowWindow(pill.window, SW_HIDE);
            return Ok(());
        }
        let current = battery.filter(|v| *v <= 100).map_or(-1, i32::from);
        BATTERY.store(current, Ordering::Relaxed);
        let mut old = RECT::default();
        let _ = GetClientRect(pill.window, &mut old);
        SetWindowPos(
            pill.window,
            Some(HWND_TOP),
            anchor - width - 6,
            (bar.bottom - height) / 2,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .map_err(|e| e.to_string())?;
        if pill.battery != current || old.right != width || old.bottom != height {
            let _ = InvalidateRect(Some(pill.window), None, false);
            pill.battery = current;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supplied_svg_renders_antialiased_at_taskbar_sizes() {
        for size in [18, 24, 32] {
            let icon = rasterize_mouse(size).unwrap();
            assert_eq!(icon.pixels.len(), (size * size * 4) as usize);
            assert_eq!(&icon.pixels[..4], &[250, 246, 242, 255]);
            assert!(
                icon.pixels.chunks_exact(4).any(|p| p == [77, 77, 77, 255]),
                "original SVG fill must be present"
            );
            assert!(
                icon.pixels.chunks_exact(4).any(|p| p[2] > 77 && p[2] < 242),
                "edges must be antialiased"
            );
        }
    }
    #[test]
    fn taskbar_percentage_never_invents_a_battery_value() {
        assert_eq!(battery_text(-1), "--%");
        assert_eq!(battery_text(101), "--%");
        assert_eq!(battery_text(0), "0%");
        assert_eq!(battery_text(95), "95%");
    }
    #[test]
    fn disabling_without_an_explorer_taskbar_never_creates_a_window() {
        update(false, Some(81)).unwrap();
    }
    #[test]
    fn native_indicator_is_click_through_never_activates_and_destroys_its_window() {
        // SAFETY: All hidden fixture windows are created, used and destroyed
        // synchronously on this thread, without modifying the real taskbar.
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Rapoo taskbar fixture"),
                WS_POPUP,
                -5000,
                -5000,
                1200,
                48,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let pill = create(parent).unwrap();
            let hwnd = pill.window;
            assert!(IsWindow(Some(hwnd)).as_bool());
            assert_eq!(GetParent(hwnd).unwrap(), parent);
            assert_eq!(
                SendMessageW(hwnd, WM_NCHITTEST, None, None).0,
                HTTRANSPARENT as isize
            );
            assert_eq!(
                SendMessageW(hwnd, WM_MOUSEACTIVATE, None, None).0,
                MA_NOACTIVATE as isize
            );
            BATTERY.store(81, Ordering::Relaxed);
            SendMessageW(hwnd, WM_PAINT, None, None);
            drop(pill);
            assert!(!IsWindow(Some(hwnd)).as_bool());
            DestroyWindow(parent).unwrap();
        }
    }
}
