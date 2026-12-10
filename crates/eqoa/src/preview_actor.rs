//! An offline encounter actor for the native cutscene exporter. Use the same dressed
//! puppet, animation, attachments, particle emitters and shadow casters as an instance.
use super::{Gpu, GpuModel, Library, Matrix44, Puppet, Renderer, Vect3, build_puppet, v3, wgpu};
use serde_json::Value;
use std::path::Path;
use vi::fpu::{Ee, F};

type Error = Box<dyn std::error::Error>;

pub struct Actor {
    body: Puppet,
    transform: Matrix44<Ee>,
    particles: crate::particles::Held,
}

fn field<'a>(object: &'a Value, key: &str) -> Result<&'a str, Error> {
    object[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing actor field {key}").into())
}

impl Actor {
    /// A single placement or a cast of placements relative to this file.
    pub fn cast(
        path: &Path,
        lib: &mut Library,
        gpu: &mut Gpu,
        arena: &str,
    ) -> Result<Vec<Self>, Error> {
        let manifest: Value = serde_json::from_slice(&std::fs::read(path)?)?;
        if let Some(entries) = manifest.get("actors") {
            let paths: Vec<String> = serde_json::from_value(entries.clone())?;
            if paths.is_empty() {
                return Err("an actor list must contain a placement".into());
            }
            return paths
                .iter()
                .map(|entry| Self::load(&path.with_file_name(entry), lib, gpu, arena))
                .collect();
        }
        Ok(vec![Self::load(path, lib, gpu, arena)?])
    }

    fn load(path: &Path, lib: &mut Library, gpu: &mut Gpu, arena: &str) -> Result<Self, Error> {
        let placement: Value = serde_json::from_slice(&std::fs::read(path)?)?;
        if !field(&placement, "world_file")?.eq_ignore_ascii_case(arena) {
            return Err(format!("actor placement is for another world than {arena}").into());
        }
        let pos: [f32; 3] = serde_json::from_value(placement["position"].clone())?;
        let facing: u8 = serde_json::from_value(placement["facing"].clone())?;
        let scale: f32 = serde_json::from_value(placement["size"].clone())?;
        if !pos.iter().all(|v| v.is_finite() && v.abs() <= 65536.0)
            || !(0.0 < scale && scale <= 100.0)
        {
            return Err("invalid actor position or size".into());
        }
        let package = path.with_file_name(field(&placement, "appearance")?);
        let appearance: Value = serde_json::from_slice(&std::fs::read(&package)?)?;
        let art_name = field(&appearance, "art_container")?;
        let art = esf::Container::open(std::fs::read(package.with_file_name(art_name))?)?;
        let model =
            u32::from_str_radix(field(&appearance, "actor_id")?.trim_start_matches("0x"), 16)?;
        if art.lookup(model as i32).is_none() {
            return Err(format!("{art_name} is missing actor {model:#010x}").into());
        }
        lib.add(art_name, art);
        let arguments: Vec<String> =
            serde_json::from_value(appearance["preview"]["arguments"].clone())?;
        let dress = crate::dressview::parse(&arguments)?;
        for item in dress.items.into_iter().filter(|i| *i != 0) {
            if lib.lookup(item as i32).is_none() {
                return Err(format!("actor weapon {item:#010x} is missing").into());
            }
        }
        let look = dress.look;
        let c = net::entity::Creature {
            name: field(&placement, "name")?.into(),
            items: dress.items,
            armor: look.armor,
            armor_tint: look.armor_tint,
            robe: look.robe as u8,
            robe_tint: look.robe_tint,
            colors: Some(net::entity::LiveColors {
                items: look.item_color.unwrap_or([[0; 4]; 3]),
                armor: look.armor_color.unwrap_or([[0; 4]; 6]),
                trim: look.trim_color.unwrap_or([[0; 4]; 6]),
                robe: look.robe_color.unwrap_or([0; 4]),
                auras: dress.pieces,
                ..Default::default()
            }),
            ..Default::default()
        };
        let entity = net::entity::Entity {
            id: 1,
            model,
            drawn_model: model,
            pos,
            actor_pos: pos,
            creature: Some(c),
            ..Default::default()
        };
        let body = build_puppet(
            lib,
            gpu,
            &entity,
            Some(look),
            0,
            0,
            None,
            false,
            false,
            false,
        )
        .ok_or("could not build the actor's body")?;
        if body.sprite.is_none() {
            return Err("preview actor has no animated skeleton".into());
        }
        let heading = f32::from(facing) * std::f32::consts::TAU / 256.0;
        let transform = Matrix44::transform(&Vect3::of(heading, 0.0, 0.0), F::new(scale), &v3(pos));
        eprintln!(
            "cutscene actor: {} at {:?}, size {scale}, model {model:#010x}, {} attachments, {} worn emitters",
            field(&placement, "name")?,
            pos,
            body.attached.len(),
            body.aura.len()
        );
        Ok(Self {
            body,
            transform,
            particles: crate::particles::Held::new(0),
        })
    }

    pub fn frame(
        &mut self,
        lib: &Library,
        renderer: &Renderer,
        queue: &wgpu::Queue,
        eye: &Vect3<Ee>,
        now: i64,
    ) -> Vec<render::billboard::Batch> {
        let p = &mut self.body;
        let cs = p.sprite.as_mut().unwrap();
        p.anims.time = now;
        cs.set_locomotion(0, &p.anims, &mut p.rand);
        cs.h.process(0, &p.anims);
        let centre = cs.h.calc_trans_about_center(&self.transform, &p.anims);
        cs.h.set_blend_matrices();
        let palette: Vec<_> = cs.h.blend.iter().map(|m| m.to_cols()).collect();
        renderer.set_instances(queue, &p.gpu, &[centre.to_cols()]);
        renderer.set_palette(queue, &p.gpu, &palette);
        for (node, model) in &p.attached {
            if let Some(n) = cs.h.nodes.get(*node as usize) {
                renderer.set_instances(queue, model, &[Matrix44::mul(&n.world, &centre).to_cols()]);
            }
        }
        crate::lod::place(&mut p.gpu, &centre, eye);
        p.centre = centre;
        p.shown = true;
        let mut emitters = Vec::new();
        p.collect_emitters(
            lib,
            0,
            p.sprite.as_ref().unwrap(),
            &centre,
            Some(true),
            &mut emitters,
        );
        self.particles.frame(lib, &emitters, eye, now)
    }

    pub fn models(&self) -> impl Iterator<Item = &GpuModel> {
        std::iter::once(&self.body.gpu).chain(self.body.attached.iter().map(|(_, m)| m))
    }
}
