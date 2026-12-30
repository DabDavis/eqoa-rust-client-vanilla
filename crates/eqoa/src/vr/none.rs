//! `headset` where there is no VR (it is Windows' alone): never one.

use super::Opened;
use super::eyes::Eye;
use crate::viewer::WorldTarget;
use render::wgpu;
use std::sync::Arc;

pub enum Headset {}

pub fn open(_: &winit::event_loop::OwnedDisplayHandle, _: Option<&Arc<winit::window::Window>>) -> Option<Opened> {
    None
}

pub fn showing() -> bool {
    false
}

pub fn drawn() -> bool {
    false
}

impl Headset {
    pub fn poll(&mut self) -> Option<bool> {
        match *self {}
    }

    pub fn begin(&mut self) {
        match *self {}
    }

    pub fn begun(&self) -> bool {
        match *self {}
    }

    pub fn shown_at(&self) -> Option<i64> {
        match *self {}
    }

    pub fn eyes(&self) -> Option<[Eye; 2]> {
        match *self {}
    }

    pub fn hands(&self) -> super::hands::Hands {
        match *self {}
    }

    pub fn board(&self) -> Option<super::pointer::Board> {
        match *self {}
    }

    pub fn rumble(&self, _: [u8; 2], _: i64) {
        match *self {}
    }

    pub fn shake(&self, _: f32, _: i64) {
        match *self {}
    }

    pub fn targets(&self) -> Option<[WorldTarget<'_>; 2]> {
        match *self {}
    }

    pub fn picture(&mut self, _: &wgpu::Device, _: (u32, u32)) -> wgpu::TextureView {
        match *self {}
    }

    pub fn show_world(&mut self, _: &wgpu::Device, _: &mut wgpu::CommandEncoder, _: Option<(&wgpu::TextureView, (u32, u32))>, _: Option<&super::panel::Panel>, _: bool) {
        match *self {}
    }

    pub fn show_picture(&mut self, _: &wgpu::Device, _: &mut wgpu::CommandEncoder, _: Option<(&wgpu::TextureView, (u32, u32))>) {
        match *self {}
    }

    pub fn lock(&mut self, _: bool) {
        match *self {}
    }

    pub fn recentre(&mut self) {
        match *self {}
    }

    pub fn end(&mut self) {
        match *self {}
    }

    pub fn quit(self) {
        match self {}
    }
}
