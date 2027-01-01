//! Native menu integration, including the same Figure used by character select.
use super::Play;
use crate::mercenarymenu::{Action, EDIT, MESSAGE, MODE, PORTRAIT};
use net::mercmenu::{self, Menu};

impl Play {
    pub(crate) fn open_native_mercenary(&mut self) {
        self.merc.native.open();
        self.merc.native_data = None;
        self.merc.native_edit = None;
        self.merc.return_native = false;
        self.merc.keys.clear();
        self.mode = MODE;
        self.ask_native_mercenary();
    }

    fn ask_native_mercenary(&mut self) {
        self.session.send(&mercmenu::read_slot(self.merc.native.slot));
        self.merc.native_asked = self.session.now();
    }

    pub(crate) fn native_mercenary_action(&mut self, message: u32) -> bool {
        if message != MESSAGE { return false; }
        if self.session.merc_menu { self.open_native_mercenary(); }
        true
    }

    pub(crate) fn native_mercenary_data(&mut self, data: &[u8]) {
        if let Some(menu) = Menu::read(data).filter(|m| m.slot == self.merc.native.slot) {
            if self.merc.native_data.as_ref().is_some_and(|old| old.generation != menu.generation || old.name != menu.name) {
                self.merc.native.close_popup();
            }
            self.merc.native_data = Some(menu);
        }
    }

    pub(crate) fn native_mercenary_edit_done(&mut self, purpose: u32, accepted: bool) -> bool {
        if purpose != EDIT { return false; }
        if let Some((menu, field)) = self.merc.native_edit.take() {
            if accepted {
                let text = String::from_utf16_lossy(&self.edit.text);
                self.session.send(&menu.set(field, text.trim()));
            }
        }
        self.mode = MODE;
        self.ask_native_mercenary();
        true
    }

    pub(crate) fn mercenary_child_closed(&mut self) {
        self.mode = 0;
        if std::mem::take(&mut self.merc.return_native) && self.session.merc_menu {
            self.mode = MODE;
            self.ask_native_mercenary();
        }
    }

    pub(crate) fn run_native_mercenary<R: crate::ui::Layout>(&mut self, vui: &vi::ui::Vui, r: &mut R) {
        if !self.session.merc_menu {
            self.mode = 0;
            return;
        }
        let mut actions = Vec::new();
        let mut cues = Vec::new();
        for (key, down) in std::mem::take(&mut self.merc.keys) {
            actions.extend(self.merc.native.key(key, down, self.merc.native_data.as_ref(), &mut cues));
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for action in actions {
            match action {
                Action::Close => {
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                Action::Slot(_) => {
                    self.merc.native_data = None;
                    self.merc.portrait = None;
                    self.merc.portrait_key = None;
                    self.ask_native_mercenary();
                }
                Action::Set(field, value) => {
                    if let Some(menu) = &self.merc.native_data {
                        self.session.send(&menu.set(field, &value));
                        self.merc.native_asked = self.session.now();
                    }
                }
                Action::Text(field) => {
                    if let Some(menu) = self.merc.native_data.clone()
                        && let Some(f) = menu.fields.iter().find(|f| f.id == field)
                    {
                        let (label, value) = (f.label.clone(), f.value.clone());
                        self.open_edit(EDIT, 15, -1, false);
                        self.edit.title = vi::ui::wide(&format!("{} · {}", menu.name, lang::text(&label)));
                        self.edit.set_text(&vi::ui::wide(&value));
                        self.merc.native_edit = Some((menu, field));
                    }
                }
                Action::Spells => {
                    if self.merc.native_data.as_ref().is_some_and(|m| m.status == "Active") {
                        self.session.send(&net::mercwin::spells_ask(self.merc.native.slot, net::mercwin::SPELLS_OPEN, 0, 0));
                    } else {
                        self.add_chat("That mercenary must be active to edit its spellbar.".into(), [1.0, 0.25, 0.25, 1.0]);
                    }
                }
                Action::Gear => self.session.send(&net::mercwin::ask(self.merc.native.slot, net::mercwin::ASK_OPEN, 0, 0)),
            }
        }
        if self.mode != MODE { return; }
        if self.session.now().saturating_sub(self.merc.native_asked) >= 3000 {
            self.ask_native_mercenary();
        }
        self.merc.native.draw(vui, r, self.merc.native_data.as_ref(), self.merc.portrait.is_some());
    }

    pub(crate) fn frame_mercenary_portrait(&mut self, lib: &esf::Library, g: &mut super::super::Gpu, now: i64, step: bool) {
        if self.mode != MODE || self.merc.native.page != crate::mercenarymenu::OVERVIEW {
            self.merc.portrait = None;
            self.merc.portrait_key = None;
            return;
        }
        let id = self.merc.native_data.as_ref().map_or(0, |m| m.entity);
        let Some(entity) = self.entities.slots.iter().flatten().find(|e| e.id == id).filter(|_| id != 0) else {
            self.merc.portrait = None;
            self.merc.portrait_key = None;
            return;
        };
        let Some(creature) = entity.creature.as_ref() else {
            self.merc.portrait = None;
            self.merc.portrait_key = None;
            return;
        };
        let key = (entity.drawn_model, super::super::look_of(creature), creature.items);
        if self.merc.portrait_key.as_ref() != Some(&key) {
            self.merc.portrait = crate::pregame::figure::Figure::new(lib, g, key.0, key.1, key.2, [0.0; 3], [0.0; 3], now);
            // An asset still streaming is retried, without substituting an invented portrait.
            self.merc.portrait_key = self.merc.portrait.as_ref().map(|_| key);
            self.merc.portrait_height = crate::pregame::figure::sprite_height(lib, key.0).unwrap_or(1.8);
        }
        if let Some(figure) = self.merc.portrait.as_mut() {
            let rebuilt = figure.refresh(lib, g, now);
            if step || rebuilt { figure.pose(g, now); }
        }
    }

    pub(crate) fn mercenary_portrait_visible(&self) -> bool {
        self.mode == MODE && self.merc.native.page == crate::mercenarymenu::OVERVIEW && !crate::hideui::hidden() && !self.loading.up() && self.merc.portrait.is_some()
    }

    pub(crate) fn draw_mercenary_portrait(&self, renderer: &render::Renderer, device: &render::wgpu::Device,
        queue: &render::wgpu::Queue, encoder: &mut render::wgpu::CommandEncoder, target: &render::wgpu::TextureView,
        depth: &render::wgpu::TextureView, size: (u32, u32)) {
        if !self.mercenary_portrait_visible() { return; }
        let Some(figure) = self.merc.portrait.as_ref() else { return };
        let Some(ui) = renderer.ui.as_ref() else { return };
        let Some(split) = ui.split else { return };
        let h = self.merc.portrait_height.max(0.5);
        let eye = glam::Vec3::new(0.0, h * 0.77, h * 1.45);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::new(0.0, h * 0.57, 0.0), glam::Vec3::Y);
        let projection = glam::camera::rh::proj::directx::perspective(38.0_f32.to_radians(), 168.0 / 190.0, 0.01, 100.0);
        let mut camera = render::View::daylight(projection * view);
        camera.eye = eye;
        camera.clear = glam::Vec3::new(0.12, 0.14, 0.12);
        let models: Vec<_> = figure.models().map(render::Draw::Model).collect();
        let rect = crate::pregame::stage::viewport_pixels(size, PORTRAIT);
        if rect[2] == 0 || rect[3] == 0 { return; }
        renderer.draw_viewport(queue, encoder, target, depth, &camera, &models, rect);
        renderer.draw_ui(device, encoder, target, depth, size, split..ui.quads.len());
    }
}
