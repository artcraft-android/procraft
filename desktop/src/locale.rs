pub fn configure() {
    let preferred = std::env::var("PROCRAFT_LANGUAGE")
        .ok()
        .filter(|tag| !tag.trim().is_empty())
        .map_or_else(system_languages, |tag| vec![tag]);
    procraft_core::configure_app_language(preferred);
}

#[cfg(target_os = "linux")]
fn system_languages() -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
    if locale.as_deref().is_some_and(|name| matches!(name.split('.').next(), Some("C" | "POSIX"))) {
        return Vec::new();
    }
    let preferred = std::env::var("LANGUAGE").unwrap_or_default();
    preferred.split(':').filter(|tag| !tag.is_empty()).map(str::to_owned).chain(locale).collect()
}

#[cfg(target_os = "macos")]
fn system_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages().to_vec().iter().map(|tag| tag.to_string()).collect()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn system_languages() -> Vec<String> {
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    use windows::core::PWSTR;

    let (mut count, mut len) = (0, 0);
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) }.is_err() {
        return Vec::new();
    }
    let mut tags = vec![0_u16; len as usize];
    // The buffer has the size requested by the first call, including the terminating nulls.
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR(tags.as_mut_ptr())), &mut len) }
        .is_err()
    {
        return Vec::new();
    }
    tags.split(|unit| *unit == 0).take_while(|tag| !tag.is_empty()).map(String::from_utf16_lossy).collect()
}
