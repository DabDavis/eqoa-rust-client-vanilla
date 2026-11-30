//! GPU evidence for the texture/HUD image path: a circle-shaped image masks its corners, a square one keeps them.
//! (The rest of this file, a pinned legacy spike fixture, left with the layer.)
use crate::modhost::ui::imgui::Bridge;
use crate::modhost::vm::host::Host;
use crate::modhost::ui::textures::Textures;
use dear_imgui_rs::Context;
use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo, WgpuRenderer};
use render::wgpu;
use std::{cell::RefCell, rc::Rc};

