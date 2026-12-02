//! Native map output routing: the minimap capture and the one overlay seam.
use render::wgpu;

/// Native minimap output routing. The underlying map preparation/draw remains upstream's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_minimap(map: &crate::map::Map, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, window: (u32,u32), size:(u32,u32), _format: wgpu::TextureFormat) {
    #[cfg(desktop)]
    crate::modhost::api::map_views::draw(map,device,enc,target,depth,window,size,_format);
    #[cfg(desktop)]
    crate::modhost::api::map_terrain::draw(map,device,enc);
    #[cfg(not(desktop))]
    map.draw_mini(device,enc,target,depth,window,size);
}

/// The host's layer over each map picture (`hooks::MapOverlay`): the guides a mod draws, over the
/// minimap's and the world map's picture, with each map's own transform.
#[cfg(desktop)]
pub(crate) struct HostMapOverlay;

#[cfg(desktop)]
pub(crate) fn map_overlay() -> Box<dyn crate::hooks::MapOverlay> {
    Box::new(HostMapOverlay)
}

#[cfg(desktop)]
impl crate::hooks::MapOverlay for HostMapOverlay {
    fn draw(&self, ui: &mut render::ui::Ui, white: usize, world: i32, project: &dyn Fn([f32; 2]) -> [f32; 2], bounds: [f32; 4], _mini: bool) {
        crate::modhost::api::guides::draw(ui, white, world, project, bounds);
    }
}

/// The minimap's frame art, taken back out of the layer's quads while a mod's view holds the
/// minimap: the art reaches farther in than the border `INSET` gives the picture (it covers the
/// picture's edge), so a circle cut from the capture would show it. Stock draws keep it.
pub(crate) fn capture_without_frame(quads: &mut Vec<render::ui::Quad>, from: usize) {
    #[cfg(desktop)]
    if crate::modhost::api::map_views::capturing() {
        quads.truncate(from);
    }
    #[cfg(not(desktop))]
    let _ = (quads, from);
}
