//! GUI-thread desktop OSD; no WebView, focus changes or device operations.
//!
//! The card is drawn with GDI+ into a 32bpp premultiplied DIB and presented via
//! `UpdateLayeredWindow`, which keeps ClearType hinting and true alpha edges
//! instead of the jagged colour-key fallback of a plain layered window.
use crate::switch_notice::{Kind, Notice, Policy};
use std::{
    cell::RefCell,
    ffi::c_void,
    rc::Rc,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::{Gdi::*, GdiPlus as gp},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
};

const CLASS: PCWSTR = w!("RapooControlSwitchNotice");
const TIMER: usize = 1;
/// Fades need a frame timer; the idle poll can stay cheap.
const TIMER_FAST: u32 = 16;
const TIMER_SLOW: u32 = 100;
const FADE_IN_MS: u128 = 150;
const FADE_OUT_MS: u128 = 180;
/// Logical pixels the card slides while fading.
const SLIDE_PX: f32 = 6.0;
type Source = Rc<dyn Fn() -> Option<(Policy, Option<Notice>)>>;

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    In(Instant),
    Hold,
    Out(Instant),
}

struct Popup {
    window: HWND,
    until: Option<Instant>,
    failed: bool,
    shown: Option<Notice>,
    deferred: Option<Notice>,
    source: Source,
    phase: Phase,
    opacity: f32,
    rendered: bool,
    geometry: Option<(POINT, SIZE)>,
    interval: u32,
}

/// Off-screen ARGB surface reused between paints of the same size.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut c_void,
    width: i32,
    height: i32,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: these handles were created on this thread and are released once.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

thread_local! {
    static POPUP: RefCell<Option<Popup>> = const { RefCell::new(None) };
    static CANVAS: RefCell<Option<Canvas>> = const { RefCell::new(None) };
    static GDIP: RefCell<Option<usize>> = const { RefCell::new(None) };
}

impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: This thread owns the window and timer.
        unsafe {
            let _ = KillTimer(Some(self.window), TIMER);
            let _ = DestroyWindow(self.window);
        }
    }
}

pub fn start(
    source: impl Fn() -> Option<(Policy, Option<Notice>)> + 'static,
) -> Result<(), String> {
    stop();
    // SAFETY: Called on the GUI thread; static callback outlives our HWND.
    unsafe {
        let mut token = 0usize;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let _ = gp::GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        GDIP.with(|g| *g.borrow_mut() = Some(token));

        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            CLASS,
            w!("Rapoo Control"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        let popup = Popup {
            window,
            until: None,
            failed: false,
            shown: None,
            deferred: None,
            source: Rc::new(source),
            phase: Phase::Idle,
            opacity: 0.0,
            rendered: false,
            geometry: None,
            interval: TIMER_SLOW,
        };
        if SetTimer(Some(window), TIMER, TIMER_SLOW, None) == 0 {
            return Err("配置提示定时器启动失败".into());
        }
        POPUP.with(|p| *p.borrow_mut() = Some(popup));
    }
    Ok(())
}

pub fn stop() {
    drop(POPUP.with(|p| p.borrow_mut().take()));
    CANVAS.with(|c| *c.borrow_mut() = None);
    if let Some(token) = GDIP.with(|g| g.borrow_mut().take()) {
        // SAFETY: token came from GdiplusStartup on this thread.
        unsafe { gp::GdiplusShutdown(token) }
    }
}

fn tick() {
    let source = POPUP.with(|p| p.borrow().as_ref().map(|p| p.source.clone()));
    let sample = source.and_then(|source| source());
    let mut job: Option<(HWND, POINT, SIZE, f32, f32)> = None;
    let mut hide: Option<HWND> = None;
    POPUP.with(|cell| {
        let mut cell = cell.borrow_mut();
        let Some(p) = cell.as_mut() else {
            return;
        };
        let now = Instant::now();
        if let Some((policy, notice)) = sample {
            if p.shown.as_ref().is_some_and(|shown| !policy.allows(shown)) {
                if !matches!(p.phase, Phase::Idle) {
                    hide = Some(p.window);
                }
                p.phase = Phase::Idle;
                p.opacity = 0.0;
                p.rendered = false;
            }
            if p.deferred
                .as_ref()
                .is_some_and(|notice| !policy.allows(notice))
            {
                p.deferred = None;
            }
            let notice = notice.filter(|notice| policy.allows(notice));
            // Keep the battery warning visible for its full duration. At most
            // one latest profile result waits, so rapid switches cannot pile up.
            let notice = match notice {
                Some(notice)
                    if matches!(notice.kind, Kind::Switch | Kind::Signal)
                        && p.shown
                            .as_ref()
                            .is_some_and(|shown| shown.kind == Kind::Battery)
                        && !matches!(p.phase, Phase::Idle) =>
                {
                    p.deferred = Some(notice);
                    None
                }
                Some(notice) => {
                    if notice.kind == Kind::Switch {
                        p.deferred = None;
                    }
                    Some(notice)
                }
                None if matches!(p.phase, Phase::Idle) => p.deferred.take(),
                None => None,
            };
            if let Some(notice) = notice {
                p.failed = notice.failed;
                p.shown = Some(notice.clone());
                p.until = Some(
                    now + Duration::from_secs(
                        if notice.failed
                            || notice.kind == Kind::Battery
                            || notice.kind == Kind::Signal
                        {
                            4
                        } else {
                            2
                        },
                    ),
                );
                // Restart from wherever the current fade stands so a fast
                // follow-up switch eases in instead of flashing back to zero.
                p.phase = Phase::In(now);
                p.geometry = None;
                p.rendered = false;
            }
        }
        let (opacity, slide) = match p.phase {
            Phase::Idle => return,
            Phase::In(start) => {
                let progress = progress(now, start, FADE_IN_MS);
                if progress >= 1.0 {
                    p.phase = Phase::Hold;
                    (1.0, 0.0)
                } else {
                    let ease = ease_out(progress);
                    let from = p.opacity;
                    (from + (1.0 - from) * ease, SLIDE_PX * (1.0 - ease))
                }
            }
            Phase::Hold => {
                if p.until.is_some_and(|until| now >= until) {
                    p.phase = Phase::Out(now);
                    (1.0, 0.0)
                } else if p.rendered {
                    return;
                } else {
                    (1.0, 0.0)
                }
            }
            Phase::Out(start) => {
                let progress = progress(now, start, FADE_OUT_MS);
                if progress >= 1.0 {
                    p.phase = Phase::Idle;
                    p.opacity = 0.0;
                    p.rendered = false;
                    hide = Some(p.window);
                    return;
                }
                let ease = ease_out(progress);
                (1.0 - ease, -SLIDE_PX * ease)
            }
        };
        p.opacity = opacity;
        if p.geometry.is_none() {
            let Some(notice) = p.shown.clone() else {
                return;
            };
            match unsafe { measure(p.window, &notice) } {
                Ok(geometry) => p.geometry = Some(geometry),
                Err(error) => {
                    crate::log(&format!("配置提示未显示：{error}"));
                    p.phase = Phase::Idle;
                    return;
                }
            }
        }
        if let Some((dst, size)) = p.geometry {
            p.rendered = true;
            job = Some((p.window, dst, size, opacity, slide));
        }
    });
    // Every exit path above must return to the idle timer after a fade ends,
    // notifications are disabled, or measuring the card fails.
    POPUP.with(|cell| {
        let mut cell = cell.borrow_mut();
        let Some(p) = cell.as_mut() else { return };
        let wanted = match p.phase {
            Phase::In(_) | Phase::Out(_) => TIMER_FAST,
            _ => TIMER_SLOW,
        };
        if wanted != p.interval {
            p.interval = wanted;
            // SAFETY: re-arming our own timer is safe on this thread.
            unsafe {
                let _ = SetTimer(Some(p.window), TIMER, wanted, None);
            }
        }
    });
    if let Some(window) = hide {
        // SAFETY: our own window, hidden without touching focus.
        unsafe {
            let _ = ShowWindow(window, SW_HIDE);
        }
    }
    if let Some((window, dst, size, opacity, slide)) = job {
        // SAFETY: only our live GUI-thread window is repainted.
        unsafe {
            if let Err(error) = render(window, dst, size, opacity, slide) {
                crate::log(&format!("配置提示未显示：{error}"));
            }
        }
    }
}

/// 0..1 progress of a fade that started at `start`.
fn progress(now: Instant, start: Instant, span: u128) -> f32 {
    (now.saturating_duration_since(start).as_millis() as f32 / span as f32).clamp(0.0, 1.0)
}

/// Windows-style ease-out; gentle start, calm landing.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

unsafe fn measure(window: HWND, notice: &Notice) -> Result<(POINT, SIZE), String> {
    let foreground = GetForegroundWindow();
    let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return Err("无法读取屏幕工作区".into());
    }
    // The game may be DPI-unaware. Move our own HWND onto its monitor before
    // measuring DPI so layout and paint use the same DPI-aware window.
    SetWindowPos(
        window,
        None,
        info.rcWork.left,
        info.rcWork.top,
        0,
        0,
        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
    )
    .map_err(|e| e.to_string())?;
    let scale = GetDpiForWindow(window).max(96) as i32;
    let px = |v: i32| v * scale / 96;
    let work = info.rcWork;
    let width = px(380).min(work.right - work.left - px(40));
    let height = px(if notice.failed { 116 } else { 106 });
    let dst = POINT {
        x: work.right - width - px(20),
        y: work.bottom - height - px(20),
    };
    Ok((
        dst,
        SIZE {
            cx: width,
            cy: height,
        },
    ))
}

unsafe fn canvas(width: i32, height: i32) -> Result<HDC, String> {
    if width <= 0 || height <= 0 {
        return Err("配置提示尺寸无效".into());
    }
    let reuse = CANVAS.with(|c| {
        let c = c.borrow();
        c.as_ref()
            .filter(|c| c.width == width && c.height == height)
            .map(|c| c.dc)
    });
    if let Some(dc) = reuse {
        return Ok(dc);
    }
    CANVAS.with(|c| *c.borrow_mut() = None);

    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    ReleaseDC(None, screen);
    if dc.is_invalid() {
        return Err("配置提示画布创建失败".into());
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
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(bitmap) => bitmap,
        Err(error) => {
            let _ = DeleteDC(dc);
            return Err(error.to_string());
        }
    };
    let previous = SelectObject(dc, bitmap.into());
    CANVAS.with(|c| {
        *c.borrow_mut() = Some(Canvas {
            dc,
            bitmap,
            previous,
            bits,
            width,
            height,
        })
    });
    Ok(dc)
}

/// Paints the card, premultiplies it and uploads it as a layered surface.
unsafe fn render(
    window: HWND,
    dst: POINT,
    size: SIZE,
    opacity: f32,
    slide: f32,
) -> Result<(), String> {
    let (width, height) = (size.cx, size.cy);
    let dc = canvas(width, height)?;
    let bits = CANVAS
        .with(|c| c.borrow().as_ref().map(|c| c.bits))
        .ok_or_else(|| "配置提示画布缺失".to_string())?;
    std::ptr::write_bytes(bits as *mut u8, 0, (width as usize) * (height as usize) * 4);

    let scale = GetDpiForWindow(window).max(96) as f32 / 96.0;
    let shown = POPUP.with(|p| p.borrow().as_ref().and_then(|p| p.shown.clone()));
    let failed = shown.as_ref().is_some_and(|notice| notice.failed);

    let mut graphics: *mut gp::GpGraphics = std::ptr::null_mut();
    if gp::GdipCreateFromHDC(dc, &mut graphics) != gp::Ok {
        return Err("配置提示绘制上下文创建失败".into());
    }
    let _ = gp::GdipSetSmoothingMode(graphics, gp::SmoothingModeAntiAlias);
    let _ = gp::GdipSetTextRenderingHint(graphics, gp::TextRenderingHintClearTypeGridFit);

    let (card_width, card_height) = (width as f32, height as f32);
    draw_card(graphics, card_width, card_height, scale);
    if let Some(notice) = shown {
        draw_content(graphics, &notice, card_width, card_height, scale, failed);
    }
    let _ = gp::GdipDeleteGraphics(graphics);

    premultiply(bits, width, height, opacity);

    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let target = POINT {
        x: dst.x,
        y: dst.y + slide.round() as i32,
    };
    if !IsWindowVisible(window).as_bool() {
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }
    let origin = POINT { x: 0, y: 0 };
    UpdateLayeredWindow(
        window,
        None,
        Some(&target),
        Some(&size),
        Some(dc),
        Some(&origin),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// GDI+ hands back straight alpha; layered windows expect premultiplied alpha.
unsafe fn premultiply(bits: *mut c_void, width: i32, height: i32, opacity: f32) {
    let fade = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (width * height) as usize);
    for pixel in pixels {
        let source = *pixel;
        let alpha = (source >> 24) & 0xFF;
        if alpha == 0 || fade == 0 {
            *pixel = 0;
            continue;
        }
        let out_alpha = alpha * fade / 255;
        let red = ((source >> 16) & 0xFF) * alpha / 255 * fade / 255;
        let green = ((source >> 8) & 0xFF) * alpha / 255 * fade / 255;
        let blue = (source & 0xFF) * alpha / 255 * fade / 255;
        *pixel = (out_alpha << 24) | (red << 16) | (green << 8) | blue;
    }
}

unsafe fn round_rect(path: *mut gp::GpPath, x: f32, y: f32, width: f32, height: f32, radius: f32) {
    let diameter = (radius * 2.0).min(width).min(height);
    let (right, bottom) = (x + width - diameter, y + height - diameter);
    let _ = gp::GdipAddPathArc(path, x, y, diameter, diameter, 180.0, 90.0);
    let _ = gp::GdipAddPathArc(path, right, y, diameter, diameter, 270.0, 90.0);
    let _ = gp::GdipAddPathArc(path, right, bottom, diameter, diameter, 0.0, 90.0);
    let _ = gp::GdipAddPathArc(path, x, bottom, diameter, diameter, 90.0, 90.0);
    let _ = gp::GdipClosePathFigure(path);
}

unsafe fn draw_card(graphics: *mut gp::GpGraphics, width: f32, height: f32, scale: f32) {
    let inset = 0.5 * scale;
    let mut path: *mut gp::GpPath = std::ptr::null_mut();
    if gp::GdipCreatePath(gp::FillModeAlternate, &mut path) != gp::Ok {
        return;
    }
    round_rect(
        path,
        inset,
        inset,
        width - inset * 2.0,
        height - inset * 2.0,
        11.0 * scale,
    );
    let mut fill: *mut gp::GpSolidFill = std::ptr::null_mut();
    let mut border: *mut gp::GpPen = std::ptr::null_mut();
    if gp::GdipCreateSolidFill(0xFCFCFCFC, &mut fill) == gp::Ok {
        let _ = gp::GdipFillPath(graphics, fill as *mut gp::GpBrush, path);
        let _ = gp::GdipDeleteBrush(fill as *mut gp::GpBrush);
    }
    if gp::GdipCreatePen1(0xFFE6E6E6, scale, gp::UnitPixel, &mut border) == gp::Ok {
        let _ = gp::GdipDrawPath(graphics, border, path);
        let _ = gp::GdipDeletePen(border);
    }
    let _ = gp::GdipDeletePath(path);
}

unsafe fn draw_content(
    graphics: *mut gp::GpGraphics,
    notice: &Notice,
    width: f32,
    height: f32,
    scale: f32,
    failed: bool,
) {
    let px = |v: f32| v * scale;
    let accent = if failed || notice.kind == Kind::Signal {
        0xFFB3372F
    } else if notice.kind == Kind::Battery {
        0xFFAA6C13
    } else {
        0xFF4F4F4F
    };

    // Header row: device glyph plus a quiet section label.
    mouse_glyph(graphics, px(16.0), px(13.0), px(16.0), accent, scale);
    text(
        graphics,
        if notice.kind == Kind::Battery {
            "低电量提醒"
        } else if notice.kind == Kind::Signal {
            "信号提醒"
        } else {
            "配置切换"
        },
        px(40.0),
        px(11.0),
        width - px(118.0),
        px(22.0),
        px(12.0),
        false,
        0xFF626262,
    );
    close_glyph(
        graphics,
        width - px(31.0),
        px(17.0),
        px(9.0),
        0xFFA6A6A6,
        scale,
    );

    // Body: the profile name is the headline, the outcome the caption.
    let caption = match &notice.detail {
        _ if notice.kind == Kind::Battery => "请及时为鼠标充电。".to_string(),
        _ if notice.kind == Kind::Signal => "回报率持续偏低，请靠近接收器或排除干扰。".to_string(),
        Some(detail) => format!("切换失败：{detail}"),
        None => "按键、DPI、报告率与指针速度已同步。".to_string(),
    };
    text(
        graphics,
        &notice.name,
        px(16.0),
        px(40.0),
        width - px(32.0),
        px(26.0),
        px(17.0),
        true,
        if failed { 0xFFB3372F } else { 0xFF202020 },
    );
    text(
        graphics,
        &caption,
        px(16.0),
        px(69.0),
        width - px(32.0),
        height - px(81.0),
        px(12.0),
        false,
        0xFF727272,
    );
}

/// Outline mouse glyph that reads as the device the app drives.
unsafe fn mouse_glyph(
    graphics: *mut gp::GpGraphics,
    left: f32,
    top: f32,
    height: f32,
    argb: u32,
    scale: f32,
) {
    let width = (height * 0.62).max(9.0);
    let mut path: *mut gp::GpPath = std::ptr::null_mut();
    let mut pen: *mut gp::GpPen = std::ptr::null_mut();
    if gp::GdipCreatePath(gp::FillModeAlternate, &mut path) != gp::Ok
        || gp::GdipCreatePen1(argb, 1.25 * scale, gp::UnitPixel, &mut pen) != gp::Ok
    {
        let _ = gp::GdipDeletePath(path);
        return;
    }
    round_rect(path, left, top, width, height, width / 2.0);
    let _ = gp::GdipDrawPath(graphics, pen, path);
    let _ = gp::GdipDrawLine(
        graphics,
        pen,
        left + width / 2.0,
        top + scale,
        left + width / 2.0,
        top + height / 3.0,
    );
    let _ = gp::GdipDeletePen(pen);
    let _ = gp::GdipDeletePath(path);
}

unsafe fn close_glyph(
    graphics: *mut gp::GpGraphics,
    left: f32,
    top: f32,
    size: f32,
    argb: u32,
    scale: f32,
) {
    let mut pen: *mut gp::GpPen = std::ptr::null_mut();
    if gp::GdipCreatePen1(argb, 1.1 * scale, gp::UnitPixel, &mut pen) != gp::Ok {
        return;
    }
    let _ = gp::GdipDrawLine(graphics, pen, left, top, left + size, top + size);
    let _ = gp::GdipDrawLine(graphics, pen, left + size, top, left, top + size);
    let _ = gp::GdipDeletePen(pen);
}

#[allow(clippy::too_many_arguments)]
unsafe fn text(
    graphics: *mut gp::GpGraphics,
    body: &str,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    size: f32,
    bold: bool,
    argb: u32,
) {
    let mut family: *mut gp::GpFontFamily = std::ptr::null_mut();
    if gp::GdipCreateFontFamilyFromName(w!("Microsoft YaHei UI"), std::ptr::null_mut(), &mut family)
        != gp::Ok
    {
        return;
    }
    let mut font: *mut gp::GpFont = std::ptr::null_mut();
    let style = if bold { gp::FontStyleBold.0 } else { 0 };
    let mut brush: *mut gp::GpSolidFill = std::ptr::null_mut();
    let mut format: *mut gp::GpStringFormat = std::ptr::null_mut();
    let ready = gp::GdipCreateFont(family, size, style, gp::UnitPixel, &mut font) == gp::Ok
        && gp::GdipCreateSolidFill(argb, &mut brush) == gp::Ok
        && gp::GdipCreateStringFormat(0, 0, &mut format) == gp::Ok;
    if ready {
        let _ = gp::GdipSetStringFormatAlign(format, gp::StringAlignmentNear);
        let _ = gp::GdipSetStringFormatLineAlign(format, gp::StringAlignmentCenter);
        let layout = gp::RectF {
            X: left,
            Y: top,
            Width: width.max(1.0),
            Height: height.max(1.0),
        };
        let wide: Vec<u16> = body.encode_utf16().collect();
        let _ = gp::GdipDrawString(
            graphics,
            PCWSTR(wide.as_ptr()),
            wide.len() as i32,
            font,
            &layout,
            format,
            brush as *const gp::GpBrush,
        );
    }
    if !format.is_null() {
        let _ = gp::GdipDeleteStringFormat(format);
    }
    if !brush.is_null() {
        let _ = gp::GdipDeleteBrush(brush as *mut gp::GpBrush);
    }
    if !font.is_null() {
        let _ = gp::GdipDeleteFont(font);
    }
    let _ = gp::GdipDeleteFontFamily(family);
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::platform::note_device_event(message, wp.0);
    match message {
        WM_TIMER if wp.0 == TIMER => {
            tick();
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            // The layered surface is the authority; nothing to repaint here.
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(window, &mut ps);
            let _ = EndPaint(window, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The layered window has no readable pixels, so capture our own surface.
    unsafe fn save_capture(name: &str) {
        let (bits, width, height) = CANVAS.with(|c| {
            let c = c.borrow();
            let canvas = c.as_ref().expect("canvas missing");
            (canvas.bits, canvas.width, canvas.height)
        });
        let source =
            std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        let mut pixels = source;
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            // Composite the premultiplied pixel over white for a viewable PNG.
            let alpha = pixel[3] as u32;
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u32) + 255 - alpha).min(255) as u8;
            }
            pixel[3] = 255;
        }
        let artifacts = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts");
        std::fs::create_dir_all(&artifacts).unwrap();
        image::save_buffer(
            artifacts.join(name),
            &pixels,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }

    /// Jump the fade to fully opaque so captures show the settled card.
    unsafe fn settle() {
        POPUP.with(|p| {
            let mut cell = p.borrow_mut();
            let popup = cell.as_mut().unwrap();
            popup.phase = Phase::Hold;
            popup.opacity = 1.0;
            popup.rendered = false;
        });
        tick();
    }

    #[test]
    fn native_popup_is_click_through_does_not_activate_and_closes() {
        let queue = Rc::new(RefCell::new(Some(Notice {
            kind: Kind::Switch,
            profile_id: Some("game".into()),
            text: "已切换至：游戏配置".into(),
            name: "游戏配置".into(),
            detail: None,
            failed: false,
        })));
        let source = queue.clone();
        let enabled = Rc::new(std::cell::Cell::new(true));
        let flag = enabled.clone();
        let active = Rc::new(RefCell::new("game".to_owned()));
        let active_profile = active.clone();
        start(move || {
            Some((
                Policy {
                    switches: flag.get(),
                    battery: flag.get(),
                    signal: flag.get(),
                    active_id: Some(active_profile.borrow().clone()),
                },
                source.borrow_mut().take(),
            ))
        })
        .unwrap();
        let window = POPUP.with(|p| p.borrow().as_ref().unwrap().window);
        unsafe {
            let foreground = GetForegroundWindow();
            tick();
            assert_eq!(GetForegroundWindow(), foreground);
            assert!(IsWindowVisible(window).as_bool());
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().interval),
                TIMER_FAST
            );
            settle();
            save_capture("switch-notice-native.png");
            let mut bounds = windows::Win32::Foundation::RECT::default();
            GetWindowRect(window, &mut bounds).unwrap();
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            assert!(GetMonitorInfoW(monitor, &mut info).as_bool());
            let dpi = GetDpiForWindow(window).max(96) as i32;
            assert_eq!(info.rcWork.right - bounds.right, 20 * dpi / 96);
            assert_eq!(info.rcWork.bottom - bounds.bottom, 20 * dpi / 96);
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
            for flag in [WS_EX_NOACTIVATE, WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW] {
                assert_ne!(style & flag.0, 0);
            }
            assert_eq!(
                SendMessageW(window, WM_NCHITTEST, None, None).0,
                HTTRANSPARENT as isize
            );
            POPUP.with(|p| p.borrow_mut().as_mut().unwrap().until = Some(Instant::now()));
            tick();
            // The card fades out instead of vanishing; still visible mid-fade.
            assert!(IsWindowVisible(window).as_bool());
            std::thread::sleep(Duration::from_millis(240));
            tick();
            assert!(!IsWindowVisible(window).as_bool());
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().interval),
                TIMER_SLOW
            );
            *queue.borrow_mut() = Some(Notice {
                kind: Kind::Switch,
                profile_id: Some("game".into()),
                text: "切换失败：回读不一致".into(),
                name: "游戏配置".into(),
                detail: Some("回读不一致".into()),
                failed: true,
            });
            tick();
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().interval),
                TIMER_FAST
            );
            settle();
            assert!(IsWindowVisible(window).as_bool());
            save_capture("switch-notice-failed-native.png");
            *queue.borrow_mut() = Some(Notice::battery(15));
            tick();
            settle();
            save_capture("low-battery-native.png");
            *queue.borrow_mut() = Some(Notice {
                kind: Kind::Switch,
                profile_id: Some("game".into()),
                text: "已切换至：游戏配置".into(),
                name: "游戏配置".into(),
                detail: None,
                failed: false,
            });
            tick();
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().shown.as_ref().unwrap().kind),
                Kind::Battery
            );
            POPUP.with(|p| {
                p.borrow_mut().as_mut().unwrap().phase =
                    Phase::Out(Instant::now() - Duration::from_secs(1))
            });
            tick();
            tick();
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().shown.as_ref().unwrap().kind),
                Kind::Switch
            );
            // A newer result arriving exactly after the battery fade replaces
            // the deferred result, which must never replay afterwards.
            let old = POPUP.with(|p| p.borrow().as_ref().unwrap().shown.clone().unwrap());
            *queue.borrow_mut() = Some(Notice::battery(10));
            tick();
            *queue.borrow_mut() = Some(old.clone());
            tick();
            POPUP.with(|p| {
                p.borrow_mut().as_mut().unwrap().phase =
                    Phase::Out(Instant::now() - Duration::from_secs(1))
            });
            tick();
            *queue.borrow_mut() = Some(Notice {
                name: "最新配置".into(),
                ..old
            });
            tick();
            assert!(POPUP.with(|p| p.borrow().as_ref().unwrap().deferred.is_none()));
            POPUP.with(|p| {
                p.borrow_mut().as_mut().unwrap().phase =
                    Phase::Out(Instant::now() - Duration::from_secs(1))
            });
            tick();
            tick();
            assert!(!IsWindowVisible(window).as_bool());
            // A silent default return must hide a visible success and drop
            // a deferred success even while the battery card is still shown.
            let success = Notice {
                kind: Kind::Switch,
                profile_id: Some("game".into()),
                text: "已切换至：游戏配置".into(),
                name: "游戏配置".into(),
                detail: None,
                failed: false,
            };
            *queue.borrow_mut() = Some(success.clone());
            tick();
            settle();
            *active.borrow_mut() = "daily".into();
            tick();
            assert!(!IsWindowVisible(window).as_bool());
            *active.borrow_mut() = "game".into();
            *queue.borrow_mut() = Some(Notice::battery(15));
            tick();
            *queue.borrow_mut() = Some(success);
            tick();
            assert!(POPUP.with(|p| p.borrow().as_ref().unwrap().deferred.is_some()));
            *active.borrow_mut() = "daily".into();
            tick();
            assert!(POPUP.with(|p| p.borrow().as_ref().unwrap().deferred.is_none()));
            POPUP.with(|p| {
                p.borrow_mut().as_mut().unwrap().phase =
                    Phase::Out(Instant::now() - Duration::from_secs(1))
            });
            tick();
            tick();
            assert!(!IsWindowVisible(window).as_bool());
            enabled.set(false);
            tick();
            assert!(!IsWindowVisible(window).as_bool());
            assert_eq!(
                POPUP.with(|p| p.borrow().as_ref().unwrap().interval),
                TIMER_SLOW
            );
            assert_eq!(GetForegroundWindow(), foreground);
            let epoch = crate::platform::device_epoch();
            let _ = SendMessageW(
                window,
                WM_POWERBROADCAST,
                Some(WPARAM(PBT_APMRESUMEAUTOMATIC as usize)),
                None,
            );
            assert!(crate::platform::device_epoch() > epoch);
            let epoch = crate::platform::device_epoch();
            let _ = SendMessageW(window, WM_DEVICECHANGE, Some(WPARAM(0x0007)), None);
            assert!(crate::platform::device_epoch() > epoch);
            stop();
            assert!(!IsWindow(Some(window)).as_bool());
        }
    }
}
