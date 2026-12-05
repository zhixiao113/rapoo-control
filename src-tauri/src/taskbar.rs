//! Small native child of Explorer's taskbar. No WebView and no helper process.
use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicI32, Ordering},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{GetLastError, COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

const CLASS: PCWSTR = w!("RapooControlTaskbarBattery");
static BATTERY: AtomicI32 = AtomicI32::new(-1);
thread_local! { static PILL: RefCell<Option<Pill>> = const { RefCell::new(None) }; }
thread_local! { static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) }; }
thread_local! { static SERVICE: RefCell<Option<Service>> = const { RefCell::new(None) }; }
#[cfg(debug_assertions)]
thread_local! { static TICKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
const SERVICE_CLASS: PCWSTR = w!("RapooControlTaskbarTimer");
const TIMER_ID: usize = 1;
struct Service {
    window: HWND,
    source: Rc<dyn Fn() -> Option<(bool, Option<u8>)>>,
    report: Rc<dyn Fn(String)>,
}
impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: The service is created and dropped only on the GUI thread.
        unsafe {
            let _ = KillTimer(Some(self.window), TIMER_ID);
            let _ = DestroyWindow(self.window);
        }
    }
}
fn tick() {
    let callbacks = SERVICE.with(|state| {
        state
            .borrow()
            .as_ref()
            .map(|s| (s.source.clone(), s.report.clone()))
    });
    if let Some((source, report)) = callbacks {
        if let Some((enabled, battery)) = source() {
            if let Some(error) = refresh(enabled, battery) {
                report(error);
            }
        }
        #[cfg(debug_assertions)]
        TICKS.with(|ticks| ticks.set(ticks.get().wrapping_add(1)));
    }
}
unsafe extern "system" fn timer_procedure(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: Windows invokes this callback for our message-only GUI window.
    if message == WM_TIMER && wp.0 == TIMER_ID {
        tick();
        LRESULT(0)
    } else {
        DefWindowProcW(window, message, wp, lp)
    }
}
/// Own a native timer independent of WebViews and the device-I/O loop. Source
/// must only read cached state; it must never perform a HID/GATT transaction.
pub fn start(
    source: impl Fn() -> Option<(bool, Option<u8>)> + 'static,
    report: impl Fn(String) + 'static,
) -> Result<(), String> {
    stop();
    unsafe {
        // SAFETY: Called from Tauri setup on its GUI thread. HWND_MESSAGE has
        // no visible surface, taskbar button, WebView, or external process.
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(timer_procedure),
            hInstance: instance.into(),
            lpszClassName: SERVICE_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            SERVICE_CLASS,
            w!("Rapoo taskbar timer"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        let service = Service {
            window,
            source: Rc::new(source),
            report: Rc::new(report),
        };
        if SetTimer(Some(window), TIMER_ID, 1000, None) == 0 {
            return Err(format!("任务栏定时器启动失败：{}", GetLastError().0));
        }
        SERVICE.with(|state| *state.borrow_mut() = Some(service));
    }
    tick();
    Ok(())
}
/// Shut down on the GUI thread when quitting the native application.
pub fn stop() {
    let service = SERVICE.with(|state| state.borrow_mut().take());
    drop(service);
    let _ = update(false, None);
}

struct MouseIcon {
    size: u32,
    pixels: Vec<u8>,
}
fn rasterize_mouse(size: u32) -> Result<MouseIcon, String> {
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../../assets/mouse-taskbar.svg"),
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
    Ok(MouseIcon {
        size,
        pixels: pixmap.take(),
    })
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    length: usize,
}
impl Surface {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        if width <= 0 || height <= 0 || width > 2048 || height > 512 {
            return Err("任务栏绘制尺寸无效".into());
        }
        // SAFETY: The memory DC and top-down 32-bit DIB are local to the GUI
        // thread. The selected bitmap is restored before either is deleted.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err("无法创建设备上下文".into());
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                Ok(bitmap) => bitmap,
                Err(error) => {
                    let _ = DeleteDC(dc);
                    return Err(error.to_string());
                }
            };
            let previous = SelectObject(dc, bitmap.into());
            if previous.is_invalid() || bits.is_null() {
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
                return Err("无法选择任务栏位图".into());
            }
            let length = width as usize * height as usize * 4;
            std::ptr::write_bytes(bits.cast::<u8>(), 0, length);
            Ok(Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                length,
            })
        }
    }
    fn pixels(&self) -> &[u8] {
        // SAFETY: Flush all GDI writes before reading this live DIB buffer.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.bits, self.length)
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
struct Frame {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}
fn text_pixels(text: &str, height: i32) -> Result<Frame, String> {
    const SCALE: i32 = 4;
    let font_height = (height * 13 / 30).max(10);
    let surface = Surface::new(128 * SCALE, (font_height + 8) * SCALE)?;
    let mut text: Vec<u16> = text.encode_utf16().collect();
    // Render a grayscale white coverage mask at 4x, then downsample to true
    // premultiplied alpha. ClearType color fringes never enter the result.
    unsafe {
        let font = CreateFontW(
            -font_height * SCALE,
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
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        if font.is_invalid() {
            return Err("无法创建任务栏字体".into());
        }
        let previous = SelectObject(surface.dc, font.into());
        SetBkMode(surface.dc, TRANSPARENT);
        SetTextColor(surface.dc, color(255, 255, 255));
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 128 * SCALE,
            bottom: (font_height + 8) * SCALE,
        };
        let drawn = DrawTextW(
            surface.dc,
            &mut text,
            &mut rect,
            DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = GdiFlush();
        SelectObject(surface.dc, previous);
        let _ = DeleteObject(font.into());
        if drawn == 0 {
            return Err("任务栏文字绘制失败".into());
        }
    }
    let width = 128;
    let mask_height = font_height + 8;
    let mut alpha = vec![0u8; (width * mask_height) as usize];
    let pixels = surface.pixels();
    for y in 0..mask_height {
        for x in 0..width {
            let mut sum = 0u32;
            for sy in 0..SCALE {
                for sx in 0..SCALE {
                    let at = (((y * SCALE + sy) * (width * SCALE) + x * SCALE + sx) * 4) as usize;
                    sum += u32::from(pixels[at]);
                }
            }
            alpha[(y * width + x) as usize] = (sum / (SCALE * SCALE) as u32) as u8;
        }
    }
    let mut bounds = (width, mask_height, 0, 0);
    for y in 0..mask_height {
        for x in 0..width {
            if alpha[(y * width + x) as usize] > 0 {
                bounds.0 = bounds.0.min(x);
                bounds.1 = bounds.1.min(y);
                bounds.2 = bounds.2.max(x + 1);
                bounds.3 = bounds.3.max(y + 1);
            }
        }
    }
    if bounds.2 == 0 {
        return Err("任务栏文字为空".into());
    }
    let (left, top, right, bottom) = bounds;
    let mut pixels = Vec::new();
    for y in top..bottom {
        for x in left..right {
            let a = alpha[(y * width + x) as usize];
            pixels.extend_from_slice(&[a, a, a, a]);
        }
    }
    Ok(Frame {
        width: right - left,
        height: bottom - top,
        pixels,
    })
}
fn render_frame(height: i32, battery: i32) -> Result<Frame, String> {
    let text = text_pixels(&battery_text(battery), height)?;
    let icon_height = (height * 18 / 30).max(14);
    let icon = rasterize_mouse(icon_height as u32)?;
    // Trim SVG's transparent side bearings before placing the label.
    let mut left = icon.size as i32;
    let mut right = 0;
    for y in 0..icon.size {
        for x in 0..icon.size {
            if icon.pixels[((y * icon.size + x) * 4 + 3) as usize] > 0 {
                left = left.min(x as i32);
                right = right.max(x as i32 + 1);
            }
        }
    }
    let icon_width = right - left;
    if icon_width <= 0 {
        return Err("任务栏鼠标图标为空".into());
    }
    let gap = (height * 4 / 30).max(3);
    let pad = (height * 2 / 30).max(1);
    let width = pad * 2 + icon_width + gap + text.width;
    let mut frame = Frame {
        width,
        height,
        pixels: vec![0; (width * height * 4) as usize],
    };
    let icon_y = (height - icon_height) / 2;
    for y in 0..icon_height {
        for x in 0..icon_width {
            let from = ((y * icon_height + left + x) * 4) as usize;
            let to = (((y + icon_y) * width + pad + x) * 4) as usize;
            frame.pixels[to..to + 4].copy_from_slice(&icon.pixels[from..from + 4]);
        }
    }
    let tint: [u8; 3] = if (0..=20).contains(&battery) {
        [220, 64, 64]
    } else {
        [30, 151, 91]
    };
    for y in 0..text.height {
        for x in 0..text.width {
            let a = text.pixels[((y * text.width + x) * 4 + 3) as usize];
            let to = (((y + (height - text.height) / 2) * width + pad + icon_width + gap + x) * 4)
                as usize;
            for (channel, value) in tint.iter().enumerate() {
                frame.pixels[to + channel] = (u16::from(*value) * u16::from(a) / 255) as u8;
            }
            frame.pixels[to + 3] = a;
        }
    }
    Ok(frame)
}
fn present(window: HWND, frame: &Frame) -> Result<(), String> {
    let surface = Surface::new(frame.width, frame.height)?;
    // SAFETY: Frame contains width*height premultiplied RGBA pixels, copied
    // into a top-down BGRA DIB. Windows copies it during UpdateLayeredWindow.
    unsafe {
        let target = std::slice::from_raw_parts_mut(surface.bits, surface.length);
        for (dst, src) in target.chunks_exact_mut(4).zip(frame.pixels.chunks_exact(4)) {
            dst.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
        }
        let size = windows::Win32::Foundation::SIZE {
            cx: frame.width,
            cy: frame.height,
        };
        let origin = windows::Win32::Foundation::POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            window,
            None,
            None,
            Some(&size),
            Some(surface.dc),
            Some(&origin),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
        .map_err(|error| error.to_string())
    }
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
    frame: Option<Frame>,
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
    // Validate the region only: the alpha surface is uploaded when its cached
    // battery/size changes; WM_PAINT never creates a background or GDI text.
    let mut paint = PAINTSTRUCT::default();
    let dc = BeginPaint(window, &mut paint);
    if !dc.is_invalid() {
        let _ = EndPaint(window, &paint);
    }
}
fn battery_text(percent: i32) -> String {
    if (0..=100).contains(&percent) {
        format!("{percent}%")
    } else {
        "--%".into()
    }
}
#[cfg(debug_assertions)]
pub(crate) fn lifecycle_probe() -> serde_json::Value {
    PILL.with(|state| unsafe {
        let state = state.borrow();
        let window = state.as_ref().map_or(HWND::default(), |pill| pill.window);
        serde_json::json!({
            "window": window.0 as usize,
            "alive": IsWindow(Some(window)).as_bool(),
            "visible": IsWindowVisible(window).as_bool(),
            "battery": BATTERY.load(Ordering::Relaxed),
            "ticks": TICKS.with(|ticks| ticks.get()),
        })
    })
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
        frame: None,
    };
    present(window, &render_frame(30, -1)?)?;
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
        let current = battery.filter(|v| *v <= 100).map_or(-1, i32::from);
        let redraw = pill.battery != current
            || pill
                .frame
                .as_ref()
                .is_none_or(|frame| frame.height != height);
        if redraw {
            pill.frame = Some(render_frame(height, current)?);
        }
        let frame = pill.frame.as_ref().unwrap();
        let width = frame.width;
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
        BATTERY.store(current, Ordering::Relaxed);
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
        if redraw {
            if let Err(error) = present(pill.window, frame) {
                pill.frame = None;
                return Err(error);
            }
            pill.battery = current;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_timer_needs_no_webview_and_stops_its_callback_and_message_window() {
        let calls = Rc::new(std::cell::Cell::new(0u32));
        let observed = calls.clone();
        start(
            move || {
                observed.set(observed.get() + 1);
                None
            },
            |_| panic!("no rendering should be requested while cache is busy"),
        )
        .unwrap();
        let window = SERVICE.with(|state| state.borrow().as_ref().unwrap().window);
        assert_eq!(calls.get(), 1);
        // SAFETY: This message-only window is owned by the current test thread.
        unsafe {
            assert!(!IsWindowVisible(window).as_bool());
            SendMessageW(window, WM_TIMER, Some(WPARAM(TIMER_ID)), None);
            assert_eq!(calls.get(), 2);
        }
        stop();
        assert!(SERVICE.with(|state| state.borrow().is_none()));
        assert!(PILL.with(|state| state.borrow().is_none()));
        unsafe {
            assert!(!IsWindow(Some(window)).as_bool());
        }
    }
    #[test]
    fn supplied_svg_renders_antialiased_at_taskbar_sizes() {
        for size in [18, 24, 32] {
            let icon = rasterize_mouse(size).unwrap();
            assert_eq!(icon.pixels.len(), (size * size * 4) as usize);
            assert_eq!(&icon.pixels[..4], &[0, 0, 0, 0]);
            assert!(
                icon.pixels.chunks_exact(4).any(|p| p[3] > 128 && p[0] > 0),
                "mouse outline color must be present"
            );
            assert!(
                icon.pixels.chunks_exact(4).any(|p| p[3] > 0 && p[3] < 255),
                "edges must be antialiased"
            );
        }
    }
    #[test]
    fn alpha_frame_has_transparent_margins_smooth_edges_and_compact_spacing() {
        for height in [22, 30, 40] {
            for battery in [-1, 0, 81, 100] {
                let frame = render_frame(height, battery).unwrap();
                assert!(frame.width < height * 3);
                assert!(frame.pixels[..(frame.width * 4) as usize]
                    .iter()
                    .all(|p| *p == 0));
                assert!(frame.pixels.chunks_exact(4).any(|p| p[3] > 0 && p[3] < 255));
                assert!(frame
                    .pixels
                    .chunks_exact(4)
                    .all(|p| p[..3].iter().all(|v| *v <= p[3])));
                let occupied: Vec<_> = (0..frame.width)
                    .filter(|x| {
                        (0..height)
                            .any(|y| frame.pixels[((y * frame.width + x) * 4 + 3) as usize] > 0)
                    })
                    .collect();
                let gaps: Vec<_> = occupied
                    .windows(2)
                    .map(|pair| pair[1] - pair[0] - 1)
                    .collect();
                assert!(*gaps.iter().max().unwrap() <= (height * 4 / 30).max(3));
                if height == 30 && battery == 81 {
                    let _ = std::fs::create_dir_all("../artifacts");
                    let mut straight = frame.pixels.clone();
                    for pixel in straight.chunks_exact_mut(4) {
                        let a = u16::from(pixel[3]);
                        for value in &mut pixel[..3] {
                            *value = (u16::from(*value) * 255)
                                .checked_div(a)
                                .unwrap_or(0)
                                .min(255) as u8;
                        }
                    }
                    image::save_buffer(
                        "../artifacts/taskbar-alpha-81.png",
                        &straight,
                        frame.width as u32,
                        height as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
            }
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
            for height in [22, 30, 40] {
                let frame = render_frame(height, 100).unwrap();
                present(hwnd, &frame).unwrap();
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect).unwrap();
                assert_eq!((rect.right, rect.bottom), (frame.width, height));
            }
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
