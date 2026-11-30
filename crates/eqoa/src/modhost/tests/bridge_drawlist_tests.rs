//! Inactive preparation: activate only after compiler handoff; no results claimed.
use super::*;
use dear_imgui_rs::Context;

fn context() -> Context {
    let mut c = Context::create();
    c.set_ini_filename::<std::path::PathBuf>(None).unwrap();
    c.io_mut().set_display_size([256., 192.]);
    c.io_mut().set_delta_time(1. / 60.);
    c.font_atlas().try_claim_legacy_renderer().unwrap().build();
    c
}







// One common GPU harness for actual primitives, clipping, and failed-owner
// recovery. No mock renderer and no success inferred from draw command counts.
fn pixel(p: &[u8], x: usize, y: usize) -> [u8; 4] {
    p[(y * 256 + x) * 4..][..4].try_into().unwrap()
}
fn red(p: [u8; 4]) -> bool {
    p[0] > 220 && p[1] < 30 && p[2] < 30
}
fn black(p: [u8; 4]) -> bool {
    p[0] < 20 && p[1] < 20 && p[2] < 20
}



