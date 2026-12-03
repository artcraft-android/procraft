//! Physical pixel density (window surface pixels per physical inch) of the display showing the
//! app's window, queried from the OS display API so Print size can match physical inches and
//! centimetres on paper to the glass.

use winit::window::Window;

/// Logical baseline DPI used when the OS cannot report a monitor's physical dimensions (e.g. a
/// virtual or remote display without EDID size).
const FALLBACK_BASE_DPI: f64 = 96.0;

/// Window surface pixels per physical inch on the monitor currently showing `window`. Falls back
/// to `96 * scale_factor` when the OS reports no physical display size.
pub fn screen_ppi(window: &Window) -> f32 {
    physical_ppi(window).unwrap_or_else(|| fallback_ppi(window.scale_factor()))
}

/// Diagonal physical pixels per inch from a monitor's pixel dimensions (`px_w`, `px_h`) and
/// physical dimensions in millimetres (`mm_w`, `mm_h`). Using the diagonal makes the result
/// invariant when a rotated monitor's EDID still reports unrotated millimetre dimensions.
#[cfg(any(not(windows), test))]
fn ppi_from_mm(px_w: f64, px_h: f64, mm_w: f64, mm_h: f64) -> Option<f32> {
    if !(px_w.is_finite()
        && px_h.is_finite()
        && mm_w.is_finite()
        && mm_h.is_finite()
        && px_w > 0.0
        && px_h > 0.0
        && mm_w > 0.0
        && mm_h > 0.0)
    {
        return None;
    }
    let ppi = (px_w.hypot(px_h) * 25.4 / mm_w.hypot(mm_h)) as f32;
    (ppi.is_finite() && ppi > 0.0).then_some(ppi)
}

/// Physical pixels per inch from horizontal and vertical DPI values, averaging both when valid.
#[cfg(any(windows, test))]
fn ppi_from_axes(dpi_x: f32, dpi_y: f32) -> Option<f32> {
    let ok = |v: f32| v.is_finite() && v > 0.0;
    match (ok(dpi_x), ok(dpi_y)) {
        (true, true) => Some((dpi_x + dpi_y) * 0.5),
        (true, false) => Some(dpi_x),
        (false, true) => Some(dpi_y),
        (false, false) => None,
    }
}

/// Estimated pixels per inch from `scale_factor` when physical display dimensions are unavailable.
fn fallback_ppi(scale_factor: f64) -> f32 {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 { scale_factor } else { 1.0 };
    (FALLBACK_BASE_DPI * scale) as f32
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn physical_ppi(window: &Window) -> Option<f32> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI, MDT_RAW_DPI};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else { return None };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return None };
    let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);
    // SAFETY: `hwnd` is this app's live window; `MonitorFromWindow` returns the monitor with the
    // largest intersection (or an invalid handle if none).
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_invalid() {
        return None;
    }
    for kind in [MDT_RAW_DPI, MDT_EFFECTIVE_DPI] {
        let (mut x, mut y) = (0u32, 0u32);
        // SAFETY: `monitor` is a valid `HMONITOR` from `MonitorFromWindow`; `x` and `y` are valid
        // writable out-pointers.
        if unsafe { GetDpiForMonitor(monitor, kind, &mut x, &mut y) }.is_ok()
            && let Some(ppi) = ppi_from_axes(x as f32, y as f32)
        {
            return Some(ppi);
        }
    }
    None
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn physical_ppi(window: &Window) -> Option<f32> {
    use objc2_core_foundation::CGSize;
    use winit::platform::macos::MonitorHandleExtMacOS;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGDisplayScreenSize(display: u32) -> CGSize;
    }

    let monitor = window.current_monitor()?;
    // `monitor.size()` is in backing pixels (logical points * backingScaleFactor), matching the
    // window surface's coordinate space across both native Retina and macOS scaled modes.
    let size = monitor.size();
    // SAFETY: `native_id()` is the current monitor's live `CGDirectDisplayID`;
    // `CGDisplayScreenSize` returns `CGSize::ZERO` if the display's physical size is unknown.
    let mm = unsafe { CGDisplayScreenSize(monitor.native_id()) };
    ppi_from_mm(f64::from(size.width), f64::from(size.height), mm.width, mm.height)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn physical_ppi(window: &Window) -> Option<f32> {
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

    let display = window.display_handle().ok()?;
    match display.as_raw() {
        #[cfg(target_os = "linux")]
        RawDisplayHandle::Wayland(wayland) => wayland_ppi(window, wayland),
        RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_) => x11_ppi(window),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn wayland_ppi(window: &Window, display: winit::raw_window_handle::WaylandDisplayHandle) -> Option<f32> {
    use wayland_client::backend::Backend;
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_output::{self, WlOutput};
    use wayland_client::protocol::wl_registry::{self, WlRegistry};
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
    use winit::platform::wayland::MonitorHandleExtWayland;

    struct OutputProbe {
        mm: Option<(i32, i32)>,
    }

    impl Dispatch<WlRegistry, GlobalListContents> for OutputProbe {
        fn event(
            _: &mut OutputProbe,
            _: &WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<OutputProbe>,
        ) {
        }
    }

    impl Dispatch<WlOutput, ()> for OutputProbe {
        fn event(
            state: &mut OutputProbe,
            _: &WlOutput,
            event: wl_output::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<OutputProbe>,
        ) {
            if let wl_output::Event::Geometry { physical_width, physical_height, .. } = event {
                state.mm = Some((physical_width, physical_height));
            }
        }
    }

    let monitor = window.current_monitor()?;
    let output_id = monitor.native_id();
    let size = monitor.size();
    // SAFETY: `display` is winit's live Wayland display; `registry_queue_init` uses a private
    // event queue and finishes before this call returns.
    #[allow(unsafe_code)]
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    let (globals, mut queue) = registry_queue_init::<OutputProbe>(&connection).ok()?;
    let qh = queue.handle();
    let output = globals.contents().with_list(|list| {
        list.iter()
            .find(|g| g.interface == WlOutput::interface().name && g.name == output_id)
            .map(|g| globals.registry().bind::<WlOutput, _, _>(g.name, g.version.min(4), &qh, ()))
    })?;
    let mut probe = OutputProbe { mm: None };
    let _ = queue.roundtrip(&mut probe);
    if output.version() >= 3 {
        output.release();
    }
    let _ = connection.flush();
    let (mm_w, mm_h) = probe.mm?;
    ppi_from_mm(f64::from(size.width), f64::from(size.height), f64::from(mm_w), f64::from(mm_h))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn x11_ppi(window: &Window) -> Option<f32> {
    use winit::platform::x11::MonitorHandleExtX11;
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;

    let monitor = window.current_monitor()?;
    let crtc = monitor.native_id();
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    if let Ok(cookie) = conn.randr_get_crtc_info(crtc, x11rb::CURRENT_TIME)
        && let Ok(info) = cookie.reply()
        && let Some(&output) = info.outputs.first()
        && let Ok(out_cookie) = conn.randr_get_output_info(output, x11rb::CURRENT_TIME)
        && let Ok(out) = out_cookie.reply()
        && let Some(ppi) = ppi_from_mm(
            f64::from(info.width),
            f64::from(info.height),
            f64::from(out.mm_width),
            f64::from(out.mm_height),
        )
    {
        return Some(ppi);
    }
    let root = conn.setup().roots.get(screen_num)?;
    ppi_from_mm(
        f64::from(root.width_in_pixels),
        f64::from(root.height_in_pixels),
        f64::from(root.width_in_millimeters),
        f64::from(root.height_in_millimeters),
    )
}

#[cfg(not(any(windows, unix)))]
fn physical_ppi(_window: &Window) -> Option<f32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppi_from_mm_is_exact_and_invariant_under_90_degree_rotation() {
        // 27" 4K display (~597mm x 336mm): ~163.3 PPI
        let landscape = ppi_from_mm(3840.0, 2160.0, 597.0, 336.0).unwrap();
        assert!((landscape - 163.33).abs() < 0.1, "{landscape}");
        // Rotated portrait with unswapped EDID mm: diagonal gives the exact same PPI
        let rotated = ppi_from_mm(2160.0, 3840.0, 597.0, 336.0).unwrap();
        assert!((rotated - landscape).abs() < 1e-5, "{rotated} vs {landscape}");
        // 14" MacBook Pro in scaled "More Space" (3600x2338 backing px on 302x196mm glass): ~302.9 PPI
        let scaled = ppi_from_mm(3600.0, 2338.0, 302.0, 196.0).unwrap();
        assert!((scaled - 302.85).abs() < 0.2, "{scaled}");
        // Missing or invalid sizes return None
        assert_eq!(ppi_from_mm(1920.0, 1080.0, 0.0, 300.0), None);
        assert_eq!(ppi_from_mm(1920.0, 1080.0, 500.0, -10.0), None);
        assert_eq!(ppi_from_mm(0.0, 1080.0, 500.0, 300.0), None);
        assert_eq!(ppi_from_mm(f64::NAN, 1080.0, 500.0, 300.0), None);
    }

    #[test]
    fn ppi_from_axes_averages_valid_axes_and_handles_missing_values() {
        assert_eq!(ppi_from_axes(163.0, 165.0), Some(164.0));
        assert_eq!(ppi_from_axes(144.0, 0.0), Some(144.0));
        assert_eq!(ppi_from_axes(f32::NAN, 220.0), Some(220.0));
        assert_eq!(ppi_from_axes(0.0, 0.0), None);
        assert_eq!(ppi_from_axes(-96.0, f32::INFINITY), None);
    }

    #[test]
    fn fallback_ppi_scales_from_96_dpi_and_guards_bad_scale() {
        assert_eq!(fallback_ppi(1.0), 96.0);
        assert_eq!(fallback_ppi(1.5), 144.0);
        assert_eq!(fallback_ppi(2.0), 192.0);
        assert_eq!(fallback_ppi(0.0), 96.0);
        assert_eq!(fallback_ppi(f64::NAN), 96.0);
    }

    #[cfg(windows)]
    #[test]
    #[allow(unsafe_code)]
    fn windows_primary_monitor_reports_positive_dpi() {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI, MDT_RAW_DPI};

        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if !monitor.is_invalid() {
            let mut found = None;
            for kind in [MDT_RAW_DPI, MDT_EFFECTIVE_DPI] {
                let (mut x, mut y) = (0u32, 0u32);
                if unsafe { GetDpiForMonitor(monitor, kind, &mut x, &mut y) }.is_ok()
                    && let Some(ppi) = ppi_from_axes(x as f32, y as f32)
                {
                    found = Some(ppi);
                    break;
                }
            }
            assert!(found.is_some_and(|ppi| ppi > 0.0 && ppi.is_finite()), "{found:?}");
        }
    }
}
