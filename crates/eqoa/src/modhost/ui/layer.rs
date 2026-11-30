//! The mods' layer over the game's frame: what the viewer's overlay slot
//! (`hooks::Overlay`) holds in this build. It owns the mod runtime, offers it
//! each window event, records its drawing before the HUD and hands it back to
//! be submitted after the scene's final resolve.
use crate::modhost::Runtime;
use crate::hooks::{Overlay, OverlayFrame};
use crate::play::Play;
use render::wgpu;
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use winit::{
    event::{ElementState, WindowEvent},
    window::Window,
};

thread_local! {
    /// The live layer's runtime, for the scripted keys of a report run
    /// (`scripted_input`), which reach it without a window event.
    static LIVE: RefCell<Weak<RefCell<Runtime>>> = const { RefCell::new(Weak::new()) };
}

pub(crate) struct Layer {
    runtime: Rc<RefCell<Runtime>>,
}

impl Layer {
    pub(crate) fn from_env() -> Self {
        let runtime = Rc::new(RefCell::new(Runtime::from_env()));
        LIVE.with(|live| *live.borrow_mut() = Rc::downgrade(&runtime));
        Self { runtime }
    }
}

/// A key a report run scripted, offered to the live layer as a window's key
/// is; false when there is none.
pub(crate) fn scripted_key(
    id: usize,
    logical: &winit::keyboard::Key,
    text: Option<&str>,
    state: ElementState,
    plain_play: bool,
) -> bool {
    let live = LIVE.with(|live| live.borrow().upgrade());
    live.is_some_and(|rt| {
        rt.borrow_mut()
            .scripted_key(id, logical, text, state, plain_play)
    })
}

/// Whether a native game window (a mercenary's inventory or spells, the dye
/// picker) owns the keyboard: its keys go to the game, not to addons. Window
/// keys and scripted keys (`scripted_input::step`) both ask this.
pub(crate) fn native_owns_keys(play: Option<&Play>) -> bool {
    play.is_some_and(|p| p.typing.is_none() && (p.merc_win_owns() || p.dyepick_owns()))
}

impl Overlay for Layer {
    fn event(
        &mut self,
        window: &Window,
        event: &WindowEvent,
        mut play: Option<&mut Play>,
    ) -> bool {
        let native_key =
            matches!(event, WindowEvent::KeyboardInput { .. }) && native_owns_keys(play.as_deref());
        let release = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Released,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Released,
            _ => false,
        };
        // A release still clears any ownership acquired before focus changed.
        if native_key && !release {
            return false;
        }
        let plain_play = crate::modhost::is_plain_play(play.as_deref_mut());
        if matches!(event, WindowEvent::KeyboardInput { .. }) {
            // where the Mods & Addons window would not be shown or usable, its key does nothing
            crate::modhost::controls::set_manager_blocked(
                play.as_deref_mut().is_none_or(|p| p.manager_key_blocked()),
            );
        }
        let consumed = self.runtime.borrow_mut().event(window, event, plain_play);
        consumed && !native_key
    }

    fn holds_mouse(&self) -> bool {
        self.runtime.borrow().captures_motion()
    }

    /// Run Lua before the native HUD consumes its drawing, but record the ImGui
    /// overlay separately: submission stays after the scene's final scale resolve.
    fn frame(&mut self, f: OverlayFrame<'_>) -> Option<wgpu::CommandBuffer> {
        let OverlayFrame {
            window,
            device,
            queue,
            format,
            target,
            play,
            walker,
            server,
            ..
        } = f;
        let window = window?;
        let probe = crate::modhost::probe::scope("mods: the world snapshot");
        let snapshot = play.map_or_else(Default::default, |p| p.host_snapshot(walker));
        drop(probe);
        let mut encoder = device.create_command_encoder(&Default::default());
        self.runtime.borrow_mut().draw(
            window,
            device,
            queue,
            format,
            &mut encoder,
            target,
            snapshot,
            server,
        );
        Some(encoder.finish())
    }

    /// Device recovery drops every GPU object. Flush addon state before the
    /// replacement runtime lazily attaches to the new device and reloads it.
    fn device_remade(&mut self) {
        self.runtime.borrow_mut().renew();
    }
}
