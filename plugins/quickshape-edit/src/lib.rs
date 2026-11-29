static CONTROLS: kit::Controls<1> = kit::Controls::new([1.0]);
kit::controls!(CONTROLS);

#[unsafe(no_mangle)]
pub extern "C" fn procraft_quickshape_edit() -> i32 {
    CONTROLS.get(0) as i32
}
