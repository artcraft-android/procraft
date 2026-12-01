//! The brush's data as the app keeps it for this plugin's engine, read and written from wherever
//! the plugin's code runs (the studio's panel, and the tip picture's file).

#[cfg(target_arch = "wasm32")]
mod app {
    #[link(wasm_import_module = "procraft")]
    unsafe extern "C" {
        pub fn brush_data_len() -> i32;
        pub fn read_brush_data(to: i32) -> i32;
        pub fn write_brush_data(from: i32, len: i32) -> i32;
        pub fn decode_image(from: i32, len: i32) -> i64;
        pub fn read_answer(to: i32) -> i32;
    }
}

/// The brush's data, as the app keeps it for this plugin's engine; none without one to edit (the
/// brush studio of the plugin's brushes open, or one of them the brush in use).
pub fn read_data() -> Option<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        let len = usize::try_from(unsafe { app::brush_data_len() }).ok()?;
        let mut data = vec![0_u8; len];
        if unsafe { app::read_brush_data(data.as_mut_ptr() as i32) } != 1 {
            return None;
        }
        Some(data)
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

pub fn write_data(data: &[u8]) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { app::write_brush_data(data.as_ptr() as i32, data.len() as i32) == 1 }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = data;
        false
    }
}

/// A PNG decoded, as RGBA (the app's utility, many times faster than this module's own code
/// would run in it). Off the app's code there is no decoder: none, and so no tip read there.
#[cfg(not(target_arch = "wasm32"))]
pub fn decode_image(_: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn decode_image(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let size = unsafe { app::decode_image(bytes.as_ptr() as i32, bytes.len() as i32) } as u64;
    let (width, height) = (size as u32, (size >> 32) as u32);
    if width == 0 || height == 0 {
        return None;
    }
    let mut out = vec![0_u8; (width as usize).checked_mul(height as usize)?.checked_mul(4)?];
    if unsafe { app::read_answer(out.as_mut_ptr() as i32) } != 1 {
        return None;
    }
    Some((width, height, out))
}
