//! What a build can attach to the game from outside: an observer of what the
//! game does (`Play::observers`) and a layer over the finished frame
//! (`App::overlay`). Both are empty in the game as it is, and the game does
//! not look for them anywhere else.
//!
//! A layer over a map's picture (`Map::overlay`) is the third; it is empty
//! too.

use crate::play::Play;
use crate::walker::Walker;
use esf::Library;
use render::wgpu;
use std::sync::Arc;
use winit::event::WindowEvent;
use winit::window::Window;

/// Told what the game does, as it does it. It reads; it changes nothing: each
/// method gets the `Play` shared, and the observer keeps its own state behind
/// `Cell`/`RefCell`, so a line added to the chat while an event is being told
/// still reaches every observer.
pub trait Observer: std::any::Any {
    /// A frame drawn begins (`Play::frame`); `game_frame` on the game's own
    /// 30 a second, not on every frame drawn.
    fn frame(&self, _play: &Play, _walker: &Walker, _lib: &Library, _game_frame: bool) {}
    /// A server event, before the game handles it.
    fn event(&self, _play: &Play, _event: &net::session::Event) {}
    /// That event, handled.
    fn handled(&self, _play: &Play) {}
    /// A line the chat box takes (`Play::add_chat`), and its speaker's span.
    fn text(&self, _text: &str, _color: [f32; 4], _speaker: Option<(u16, u16)>) {}
    /// A damage or healing figure: who, how much, whom, its colour and tag.
    fn hit(&self, _play: &Play, _attacker: u32, _amount: i32, _defender: u32, _rgb: Option<[u8; 3]>, _tag: Option<net::session::NumberTag>) {}
    /// The art turned (F9, `Play::art_changed`).
    fn art_changed(&self) {}
    /// The parts of the HUD this observer holds back this frame (`hideui`).
    fn held(&self, _play: &Play) -> crate::hideui::Parts {
        crate::hideui::Parts::NONE
    }
}

/// A layer drawn over the finished frame, offered each window event first.
pub trait Overlay {
    /// A window event before the game has it: true when the layer took it.
    fn event(&mut self, _window: &Window, _event: &WindowEvent, _play: Option<&mut Play>) -> bool {
        false
    }
    /// The layer holds the mouse (a drag of its own): its motion is not the
    /// look's.
    fn holds_mouse(&self) -> bool {
        false
    }
    /// This frame's layer: its commands, submitted after the scene's.
    fn frame(&mut self, _f: OverlayFrame<'_>) -> Option<wgpu::CommandBuffer> {
        None
    }
    /// The graphics device was made again (`viewer::recover`).
    fn device_remade(&mut self) {}
}

/// What a layer draws with (`viewer`'s frame).
#[allow(dead_code)] // a layer reads these; none is attached in this tree
pub struct OverlayFrame<'a> {
    /// None where there is no window to draw into (a test).
    pub window: Option<&'a Arc<Window>>,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub size: (u32, u32),
    pub target: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub ui: Option<&'a mut render::ui::Ui>,
    pub view_proj: Option<glam::Mat4>,
    pub play: Option<&'a Play>,
    pub walker: Option<&'a Walker>,
    pub server: Option<&'a str>,
}

/// A layer over a map's picture (`Map::overlay`).
pub trait MapOverlay {
    /// Over a map's picture, under its frame: `project` puts a world point on
    /// it, `bounds` is its rectangle, `mini` whether it is the minimap.
    fn draw(&self, _ui: &mut render::ui::Ui, _white: usize, _world: i32, _project: &dyn Fn([f32; 2]) -> [f32; 2], _bounds: [f32; 4], _mini: bool) {}
}
