// The Chat mod's box keeps the size and place the player dragged (saved in frame units) and HUD Scale multiplies
// on top, in both interfaces. Included by start_menu_chat_tests.rs.

/// The mod's claimed box (window pixels), found by sampling the pointer claim, in a window of `win`.
fn chat_scale_box(vm: u64, win: (u32, u32)) -> (f64, f64, f64, f64) {
    use crate::modhost::ui::pointer as pointer_api;
    pointer_api::position([0.0, 0.0], true, win);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut y = 0.0;
    while y < win.1 as f64 {
        let mut x = 0.0;
        while x < win.0 as f64 {
            if pointer_api::point_in_vm_claim(vm, x, y) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
            x += 2.0;
        }
        y += 2.0;
    }
    (x0, y0, x1, y1)
}

