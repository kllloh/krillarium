//! The graphics card side: uploads the models and draws a frame in layers.

use crate::burrows::{Burrows, GLASS_H, GLASS_W, TOP};
use crate::coats::Coat;
use crate::genes::Kind;
use crate::guide::{Who, PAGES};
use crate::land::Land;
use crate::models::{self, Mesh, Vert};
use crate::shaders;
use macroquad::math::{vec3, vec4, Mat4, Vec3, Vec4};
use macroquad::miniquad::*;

/// gl.js asks each plugin for its version; this one is docs/depth.js.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
extern "C" fn depth_crate_version() -> u32 {
    1
}

const SHADOW: u32 = 1536;
const MAX_CREATURES: usize = 200;
const MAX_SPARKS: usize = 1600;
const MAX_SHAPES: usize = 1200;

/// Directions of the fixed isometric camera: to the viewer, right, and up.
pub const VIEW: Vec3 = Vec3::new(0.612_372_4, 0.5, 0.612_372_4);
pub const RIGHT: Vec3 = Vec3::new(std::f32::consts::FRAC_1_SQRT_2, 0.0, -std::f32::consts::FRAC_1_SQRT_2);
pub const UP: Vec3 = Vec3::new(-0.353_553_4, 0.866_025_4, -0.353_553_4);

/// Where the globe is seen from. Turning the globe one way is the same as
/// walking round it the other way, so nothing inside has to move.
#[derive(Clone, Copy)]
pub struct Eye {
    pub view: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// How far round, in radians.
    pub yaw: f32,
}
impl Default for Eye {
    fn default() -> Eye {
        Eye::at(0.0)
    }
}
impl Eye {
    pub fn at(yaw: f32) -> Eye {
        let r = macroquad::math::Mat3::from_rotation_y(yaw);
        Eye { view: r * VIEW, right: r * RIGHT, up: r * UP, yaw }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Uniforms {
    vp: Mat4,
    lvp: Mat4,
    light: Vec4,
    lamp: Vec4,
    sky: Vec4,
    gnd: Vec4,
    view: Vec4,
    right: Vec4,
    up: Vec4,
    water: Vec4,
    season: Vec4,
    grow: Vec4,
    grow2: Vec4,
    cam: Vec4,
    extra: Vec4,
    soil: Vec4,
    eye: Vec4,
    head: Vec4,
    ripples: [Vec4; 8],
    flies: [Vec4; 6],
}

fn meta(images: &[&str]) -> ShaderMeta {
    use UniformType::{Float4 as F, Mat4 as M};
    let u = UniformDesc::new;
    let mut uniforms = vec![u("u_vp", M), u("u_lvp", M)];
    for n in ["u_light", "u_lamp", "u_sky", "u_gnd", "u_view", "u_right", "u_up", "u_water", "u_season", "u_grow", "u_grow2", "u_cam", "u_extra", "u_soil", "u_eye", "u_head"] {
        uniforms.push(u(n, F));
    }
    uniforms.push(u("u_ripples", F).array(8));
    uniforms.push(u("u_flies", F).array(6));
    ShaderMeta { images: images.iter().map(|s| s.to_string()).collect(), uniforms: UniformBlockLayout { uniforms } }
}

/// One krill or insect.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Creature {
    pub pos: [f32; 4],
    pub dir: [f32; 4],
    pub tint: [f32; 4],
    /// Its own colour and build; see `coats`.
    pub look: [f32; 4],
}

/// Which little drawing a particle is, in the order the shader knows them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Glow,
    Drop,
    Bubble,
    Leaf,
    Flake,
    Star,
    Streak,
    Ring,
    Puff,
    Beam,
    /// A drowsy letter z.
    Zed,
    Heart,
    /// For animals in low spirits.
    Cloud,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Spark {
    pub pos: [f32; 4],
    color: [f32; 4],
    shape: [f32; 4],
}
impl Spark {
    pub fn is(&self, look: Look) -> bool {
        self.shape[0] == look as u8 as f32
    }
    /// `glow` 0 paints over what is behind; 1 adds light to it.
    pub fn new(look: Look, p: Vec3, size: f32, color: [f32; 4], turn: f32, stretch: f32, glow: f32) -> Self {
        Spark { pos: [p.x, p.y, p.z, size], color, shape: [look as u8 as f32, turn, stretch, glow] }
    }
}

/// One rounded box or line on the panel, in real pixels.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Shape {
    pub rect: [f32; 4],
    pub fill: [f32; 4],
    pub line: [f32; 4],
    pub shape: [f32; 4],
}

/// An animal whose eyes the picture is seen through.
#[derive(Clone, Copy)]
pub struct Pov {
    pub at: Vec3,
    /// The way it faces, and how far it has come.
    pub head: Vec3,
    pub way: f32,
    /// How open its eyes are.
    pub open: f32,
    /// How deep in the soil it is, and how close to the glass, 0 to 1.
    pub buried: f32,
    pub pane: f32,
}

/// Everything that changes from frame to frame.
#[derive(Default)]
pub struct Frame {
    /// Plane point at the middle of the view, and its half size in globe radii.
    pub centre: (f32, f32),
    pub half: (f32, f32),
    pub pixel: f32,
    pub time: f32,
    pub eye: Eye,
    /// When set, `half` and `centre` are tangents and `pixel` is per unit of distance.
    pub pov: Option<Pov>,
    /// Brightness of the lamp, 0 to 1.
    pub glow: f32,
    pub level: f32,
    /// How high water stands in the tunnels, and how wet the soil is.
    pub soil: (f32, f32),
    pub bloom: f32,
    pub rot: f32,
    pub wilt: f32,
    pub seasons: [f32; 4],
    pub fern: f32,
    pub weed: f32,
    pub weeds_shown: f32,
    pub moss: f32,
    pub flowers: f32,
    pub shrooms: f32,
    /// How far waterweed and land plants have adapted to warmth, -1 to 1.
    pub strains: [f32; 2],
    /// Where the sun or moon is, and 1 for sun.
    pub sun: (f32, f32, f32),
    pub ripples: Vec<Vec4>,
    pub flies: Vec<Vec4>,
    pub krill: Vec<Creature>,
    pub beetles: Vec<Creature>,
    pub fireflies: Vec<Creature>,
    pub ants: Vec<Creature>,
    pub spiders: Vec<Creature>,
    pub perch: Vec<Creature>,
    /// Particles: in the room behind, under water, in the air, and in front.
    pub sparks: [Vec<Spark>; 4],
}

#[derive(Clone, Copy)]
struct Model {
    vb: BufferId,
    ib: BufferId,
    n: i32,
}

/// The picture on an open page of the field guide.
pub struct Portrait {
    pub page: usize,
    /// How an animal looks.
    pub coat: Option<Coat>,
    /// Only a shape is shown until it has been found.
    pub known: bool,
    /// Where, in points.
    pub rect: [f32; 4],
    pub time: f32,
}

struct World {
    seed: u64,
    /// Which arrangement of trinkets this shows.
    rev: u32,
    ground_rev: u32,
    land: Model,
    water: Model,
    props: Model,
    flora: [Model; 4],
    decor: Vec<Model>,
}

pub struct Gfx {
    land: Pipeline,
    solid: Pipeline,
    creature: Pipeline,
    room: Pipeline,
    glass: Pipeline,
    tunnel: Pipeline,
    lids: Pipeline,
    water: Pipeline,
    spark: Pipeline,
    shade: Pipeline,
    shape: Pipeline,
    shadow_pass: RenderPass,
    shadow_map: TextureId,
    /// Tunnels at the glass and over the ground, which change they show, and when.
    tunnels: [TextureId; 2],
    dug: (u32, f32),
    square: Model,
    creatures: [(Model, BufferId); 6],
    sparks: [BufferId; 4],
    shapes: BufferId,
    fittings: Model,
    world: Option<World>,
    copy: Pipeline,
    /// Where the picture goes first when it is drawn small, and its size.
    small: Option<(RenderPass, TextureId, TextureId, (u32, u32))>,
    /// The last plant drawn for the guide: its page, height and reach.
    sitter: Option<(usize, Model, f32, f32)>,
}

fn upload(ctx: &mut dyn RenderingBackend, m: &Mesh) -> Model {
    Model {
        vb: ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&m.v)),
        ib: ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&m.i)),
        n: m.i.len() as i32,
    }
}

impl Gfx {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Result<Gfx, ShaderError> {
        let blend = |source, dest| Some(BlendState::new(Equation::Add, source, dest));
        let over = blend(BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        let premultiplied = blend(BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        let flat = PipelineParams { color_blend: over, ..Default::default() };
        let thick = PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..Default::default() };
        // Clear things are hidden by solid ones but hide nothing themselves. The
        // library only tests depth when it also writes it, so `see_through`
        // turns the writing off again.
        let sheet = PipelineParams { color_blend: over, ..thick };
        let dots = PipelineParams { color_blend: premultiplied, ..thick };

        let per_vertex = BufferLayout { stride: std::mem::size_of::<Vert>() as i32, ..Default::default() };
        let per_item = BufferLayout { step_func: VertexStep::PerInstance, step_rate: 1, ..Default::default() };
        use VertexFormat::{Float2, Float3, Float4};
        let model = [
            VertexAttribute::new("in_pos", Float3),
            VertexAttribute::new("in_root", Float3),
            VertexAttribute::new("in_normal", Float3),
            VertexAttribute::new("in_color", Float4),
            VertexAttribute::new("in_params", Float4),
        ];
        let each = |names: &[&'static str]| names.iter().map(|n| VertexAttribute::with_buffer(n, Float4, 1)).collect::<Vec<_>>();
        let corner = VertexAttribute::new("in_corner", Float2);

        let mut build = |vs: &str, fs: &str, images: &[&str], layout: &[BufferLayout], attrs: &[VertexAttribute], params: &[PipelineParams]| -> Result<Vec<Pipeline>, ShaderError> {
            let meta = if vs == shaders::SHAPE_VERT {
                ShaderMeta { images: vec![], uniforms: UniformBlockLayout { uniforms: vec![UniformDesc::new("u_screen", Float4Uniform)] } }
            } else {
                meta(images)
            };
            let sh = ctx.new_shader(ShaderSource::Glsl { vertex: vs, fragment: fs }, meta)?;
            Ok(params.iter().map(|p| ctx.new_pipeline(layout, attrs, sh, *p)).collect())
        };
        const SHADE: &[&str] = &["shadow"];
        #[allow(non_upper_case_globals)]
        const Float4Uniform: UniformType = UniformType::Float4;

        let solid_v = shaders::solid_vert();
        let solid = build(&solid_v, &shaders::solid_frag(), SHADE, &[per_vertex.clone()], &model, &[thick])?;
        let land = build(&solid_v, &shaders::land_frag(), &["shadow", "burrows", "furrows"], &[per_vertex.clone()], &model, &[thick])?;
        let shade = build(&shaders::shadow_vert(), shaders::SHADOW_FRAG, &[], &[per_vertex.clone()], &model, &[thick])?;
        let water = build(&shaders::water_vert(), &shaders::water_frag(), &[], &[per_vertex.clone()], &model, &[sheet])?;
        let attrs: Vec<_> = model.iter().cloned().chain(each(&["i_pos", "i_dir", "i_tint", "i_look"])).collect();
        let creature = build(&shaders::creature_vert(), &shaders::creature_frag(), SHADE, &[per_vertex, per_item.clone()], &attrs, &[thick])?;
        let plane_v = shaders::plane_vert();
        let room = build(&plane_v, &shaders::room_frag(), &[], &[BufferLayout::default()], &[corner.clone()], &[flat])?;
        let glass = build(&plane_v, &shaders::glass_frag(), &[], &[BufferLayout::default()], &[corner.clone()], &[flat])?;
        let tunnel = build(&plane_v, &shaders::tunnel_frag(), &[], &[BufferLayout::default()], &[corner.clone()], &[flat])?;
        let lids = build(&plane_v, &shaders::lids_frag(), &[], &[BufferLayout::default()], &[corner.clone()], &[flat])?;
        let pair = [BufferLayout::default(), per_item];
        let attrs: Vec<_> = [corner.clone()].into_iter().chain(each(&["i_pos", "i_color", "i_shape"])).collect();
        let spark = build(&shaders::spark_vert(), &shaders::spark_frag(), &[], &pair, &attrs, &[dots])?;
        let attrs: Vec<_> = [corner].into_iter().chain(each(&["i_rect", "i_fill", "i_line", "i_shape"])).collect();
        let shape = build(shaders::SHAPE_VERT, shaders::SHAPE_FRAG, &[], &pair, &attrs, &[PipelineParams { color_blend: premultiplied, ..Default::default() }])?;

        let copy = ctx.new_shader(
            ShaderSource::Glsl { vertex: shaders::COPY_VERT, fragment: shaders::COPY_FRAG },
            ShaderMeta { images: vec!["picture".into()], uniforms: UniformBlockLayout { uniforms: vec![] } },
        )?;
        let copy = ctx.new_pipeline(&[BufferLayout::default()], &[VertexAttribute::new("in_corner", Float2)], copy, PipelineParams::default());

        let target = |ctx: &mut dyn RenderingBackend, format| {
            ctx.new_render_texture(TextureParams {
                width: SHADOW,
                height: SHADOW,
                format,
                min_filter: FilterMode::Nearest,
                mag_filter: FilterMode::Nearest,
                ..Default::default()
            })
        };
        let shadow_map = target(ctx, TextureFormat::RGBA8);
        let depth = target(ctx, TextureFormat::Depth);
        let shadow_pass = ctx.new_render_pass(shadow_map, Some(depth));

        let tunnels = [(GLASS_W, GLASS_H, TextureWrap::Repeat), (TOP, TOP, TextureWrap::Clamp)].map(|(w, h, wrap)| {
            let soft = FilterMode::Linear;
            ctx.new_texture_from_data_and_format(&vec![0; w * h * 4], TextureParams { width: w as u32, height: h as u32, wrap, min_filter: soft, mag_filter: soft, ..Default::default() })
        });

        let square = Model {
            vb: ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&models::SQUARE)),
            ib: ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&models::SQUARE_INDEX)),
            n: 6,
        };
        let creatures = [models::krill(), models::beetle(), models::firefly(), models::ant(), models::spider(), models::perch()]
            .map(|m| (upload(ctx, &m), ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Creature>(MAX_CREATURES))));
        let sparks = [0; 4].map(|_| ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Spark>(MAX_SPARKS)));
        let shapes = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Shape>(MAX_SHAPES));
        let fittings = upload(ctx, &models::fittings());
        Ok(Gfx {
            land: land[0],
            solid: solid[0],
            creature: creature[0],
            room: room[0],
            glass: glass[0],
            tunnel: tunnel[0],
            lids: lids[0],
            water: water[0],
            spark: spark[0],
            shade: shade[0],
            shape: shape[0],
            shadow_pass,
            shadow_map,
            tunnels,
            dug: (0, -9.0),
            square,
            creatures,
            sparks,
            shapes,
            fittings,
            world: None,
            copy,
            small: None,
            sitter: None,
        })
    }

    /// Build the landscape's models, unless they are already here.
    fn settle(&mut self, ctx: &mut dyn RenderingBackend, land: &Land) {
        if let Some(w) = self.world.as_mut().filter(|w| w.seed == land.seed) {
            if w.ground_rev != land.ground_rev {
                for m in [w.land, w.water] {
                    ctx.delete_buffer(m.vb);
                    ctx.delete_buffer(m.ib);
                }
                w.ground_rev = land.ground_rev;
                w.land = upload(ctx, &models::land(land));
                w.water = upload(ctx, &models::water(land));
            }
            if w.rev != land.rev {
                for m in [w.props].into_iter().chain(w.flora).chain(w.decor.drain(..)) {
                    ctx.delete_buffer(m.vb);
                    ctx.delete_buffer(m.ib);
                }
                w.rev = land.rev;
                w.props = upload(ctx, &models::props(land));
                w.flora = models::flora(land).map(|m| upload(ctx, &m));
                w.decor = land.trinkets.iter().map(|t| upload(ctx, &models::decoration(land, t))).collect();
            }
            return;
        }
        if let Some(w) = self.world.take() {
            for m in [w.land, w.water, w.props].into_iter().chain(w.flora).chain(w.decor) {
                ctx.delete_buffer(m.vb);
                ctx.delete_buffer(m.ib);
            }
        }
        self.world = Some(World {
            seed: land.seed,
            rev: land.rev,
            ground_rev: land.ground_rev,
            decor: land.trinkets.iter().map(|t| upload(ctx, &models::decoration(land, t))).collect(),
            land: upload(ctx, &models::land(land)),
            water: upload(ctx, &models::water(land)),
            props: upload(ctx, &models::props(land)),
            flora: models::flora(land).map(|m| upload(ctx, &m)),
        });
    }

    /// Make sure there is a picture of this size to draw into.
    fn canvas(&mut self, ctx: &mut dyn RenderingBackend, size: (u32, u32)) -> RenderPass {
        if let Some((pass, _, _, had)) = self.small {
            if had == size {
                return pass;
            }
        }
        self.drop_canvas(ctx);
        let part = |ctx: &mut dyn RenderingBackend, format, filter| {
            ctx.new_render_texture(TextureParams { width: size.0, height: size.1, format, min_filter: filter, mag_filter: filter, ..Default::default() })
        };
        let colour = part(ctx, TextureFormat::RGBA8, FilterMode::Linear);
        let depth = part(ctx, TextureFormat::Depth, FilterMode::Nearest);
        let pass = ctx.new_render_pass(colour, Some(depth));
        self.small = Some((pass, colour, depth, size));
        pass
    }
    fn drop_canvas(&mut self, ctx: &mut dyn RenderingBackend) {
        if let Some((pass, _, depth, _)) = self.small.take() {
            ctx.delete_render_pass(pass); // takes the colour with it
            ctx.delete_texture(depth);
        }
    }

    /// `window` is in real pixels. `detail` below 1 draws fewer of them.
    pub fn draw(&mut self, ctx: &mut dyn RenderingBackend, land: &Land, burrows: &Burrows, f: &Frame, window: (f32, f32), detail: f32) {
        self.settle(ctx, land);
        // Digging is slow, so a few pictures of it a second are plenty.
        if self.dug.0 != burrows.rev && (f.time - self.dug.1).abs() > 0.2 {
            self.dug = (burrows.rev, f.time);
            for (t, sheet) in self.tunnels.iter().zip([&burrows.glass, &burrows.top]) {
                let wide: Vec<u8> = sheet.iter().flat_map(|v| [*v, *v, *v, 255]).collect();
                ctx.texture_update(*t, &wide);
            }
        }
        let pass = if detail < 0.99 {
            Some(self.canvas(ctx, (((window.0 * detail) as u32).max(16), ((window.1 * detail) as u32).max(16))))
        } else {
            self.drop_canvas(ctx);
            None
        };
        let pixel = f.pixel / detail;
        let w = self.world.as_ref().unwrap();

        // The lamp belongs to the room, so its slant stays put as the globe turns.
        let Eye { view, right, up, yaw } = f.eye;
        let round = macroquad::math::Mat3::from_rotation_y(yaw);
        let light = vec3(-0.16, 1.0, 0.46).normalize();
        let day = (f.glow * 2.2).clamp(0.0, 1.0);
        let mix = |a: Vec3, b: Vec3| a.lerp(b, day);
        let lamp = vec3(1.0, 0.93, 0.80);
        // At night a little moonlight keeps the shapes readable.
        let lamp = mix(vec3(0.42, 0.60, 1.0), lamp);
        let strength = 0.26 + 0.66 * day;
        let sky = mix(vec3(0.20, 0.29, 0.52), vec3(0.50, 0.62, 0.68));
        let gnd = mix(vec3(0.11, 0.15, 0.29), vec3(0.33, 0.34, 0.40));

        let (cx, cy) = f.centre;
        let (zx, zy) = (1.0 / f.half.0, 1.0 / f.half.1);
        let rows = |x: Vec4, y: Vec4, z: Vec4| Mat4::from_cols(x, y, z, vec4(0.0, 0.0, 0.0, 1.0)).transpose();
        let vp = rows((right * zx).extend(-cx * zx), (up * zy).extend(-cy * zy), (-view * 0.4).extend(0.0));
        let vp = match f.pov {
            None => vp,
            Some(p) => {
                // Seen in perspective, from the animal's eye.
                let (near, far) = (0.012, 3.2);
                let ahead = (-view).extend(view.dot(p.at));
                let x = right.extend(-right.dot(p.at)) - ahead * cx;
                let y = up.extend(-up.dot(p.at)) - ahead * cy;
                let mut z = ahead * ((far + near) / (far - near));
                z.w -= 2.0 * far * near / (far - near);
                Mat4::from_cols(x * zx, y * zy, z, ahead).transpose()
            }
        };
        let side = light.cross(Vec3::Z).normalize();
        let fore = side.cross(light);
        let [light, side, fore] = [light, side, fore].map(|v| round * v);
        let lvp = rows((side * 0.95).extend(0.0), (fore * 0.95).extend(0.0), (-light * 0.8).extend(0.0));

        let mut ripples = [vec4(9.0, 9.0, 0.0, 0.0); 8];
        ripples.iter_mut().zip(&f.ripples).for_each(|(a, b)| *a = *b);
        let mut flies = [Vec4::ZERO; 6];
        flies.iter_mut().zip(&f.flies).for_each(|(a, b)| *a = *b);
        let mut u = Uniforms {
            vp,
            lvp,
            light: light.extend(strength),
            lamp: lamp.extend(day),
            sky: sky.extend(1.0 - day),
            gnd: gnd.extend(f.time),
            view: view.extend(pixel),
            right: right.extend(0.0),
            up: up.extend(0.0),
            water: vec4(f.level, f.bloom, f.rot, f.wilt),
            season: f.seasons.into(),
            grow: vec4(f.fern, f.weed, f.moss, f.flowers),
            grow2: vec4(f.weeds_shown, f.shrooms, f.strains[0], f.strains[1]),
            cam: vec4(cx, cy, zx, zy),
            extra: Vec4::ZERO,
            soil: vec4(f.soil.0, f.soil.1, f.pov.map_or(0.0, |p| p.buried), f.pov.map_or(0.0, |p| p.pane)),
            eye: f.pov.map_or(Vec4::ZERO, |p| p.at.extend(1.0)),
            head: f.pov.map_or(Vec4::ZERO, |p| p.head.extend(p.way)),
            ripples,
            flies,
        };
        let shadow = [self.shadow_map];
        let herds = [&f.krill, &f.beetles, &f.fireflies, &f.ants, &f.spiders, &f.perch];
        for ((_, b), items) in self.creatures.iter().zip(herds) {
            if !items.is_empty() {
                ctx.buffer_update(*b, BufferSource::slice(&items[..items.len().min(MAX_CREATURES)]));
            }
        }
        for (b, s) in self.sparks.iter().zip(&f.sparks) {
            if !s.is_empty() {
                ctx.buffer_update(*b, BufferSource::slice(&s[..s.len().min(MAX_SPARKS)]));
            }
        }

        fn model(ctx: &mut dyn RenderingBackend, m: &Model, images: &[TextureId]) {
            ctx.apply_bindings_from_slice(&[m.vb], m.ib, images);
            ctx.draw(0, m.n, 1);
        }
        fn set(ctx: &mut dyn RenderingBackend, p: &Pipeline, u: &Uniforms) {
            ctx.apply_pipeline(p);
            ctx.apply_uniforms(UniformsSource::table(u));
        }
        fn see_through(on: bool) {
            unsafe { gl::glDepthMask(!on as _) }
        }
        let sparks = |ctx: &mut dyn RenderingBackend, u: &Uniforms, k: usize| {
            let n = f.sparks[k].len().min(MAX_SPARKS) as i32;
            if n > 0 {
                set(ctx, &self.spark, u);
                ctx.apply_bindings_from_slice(&[self.square.vb, self.sparks[k]], self.square.ib, &[]);
                see_through(true);
                ctx.draw(0, 6, n);
                see_through(false);
            }
        };

        ctx.begin_pass(Some(self.shadow_pass), PassAction::clear_color(1.0, 1.0, 1.0, 1.0));
        set(ctx, &self.shade, &u);
        for m in [&w.land, &w.props].into_iter().chain(&w.flora).chain(&w.decor) {
            model(ctx, m, &[]);
        }
        ctx.end_render_pass();

        let clear = PassAction::clear_color(0.92, 0.94, 0.94, 1.0);
        match pass {
            Some(p) => ctx.begin_pass(Some(p), clear),
            None => ctx.begin_default_pass(clear),
        }
        // The room, then the air inside the globe.
        let sun = vec4(f.sun.0, f.sun.1, f.sun.2, 0.0);
        // Inside, it needs a direction: beyond the far side of the globe.
        let sun = f.pov.map_or(sun, |_| (round * vec3(-0.9 + f.sun.0 * 0.7, 0.62 + f.sun.1 * 0.5, -0.9 - f.sun.0 * 0.7)).normalize().extend(f.sun.2));
        u.extra = sun;
        set(ctx, &self.room, &u);
        model(ctx, &self.square, &[]);
        sparks(ctx, &u, 0);
        u.extra = Vec4::ZERO;
        set(ctx, &self.glass, &u);
        model(ctx, &self.square, &[]);

        set(ctx, &self.land, &u);
        model(ctx, &w.land, &[self.shadow_map, self.tunnels[0], self.tunnels[1]]);
        set(ctx, &self.solid, &u);
        model(ctx, &w.props, &shadow);
        for m in &w.flora {
            model(ctx, m, &shadow);
        }
        // Decorations keep more of their colour under water.
        u.extra.y = 0.55;
        set(ctx, &self.solid, &u);
        for m in &w.decor {
            model(ctx, m, &shadow);
        }
        u.extra = Vec4::ZERO;
        set(ctx, &self.creature, &u);
        for ((m, b), items) in self.creatures.iter().zip(herds) {
            if !items.is_empty() {
                ctx.apply_bindings_from_slice(&[m.vb, *b], m.ib, &shadow);
                ctx.draw(0, m.n, items.len().min(MAX_CREATURES) as i32);
            }
        }
        u.extra = Vec4::ZERO;
        // What lies beyond the surface is drawn before it.
        let below = f.pov.is_some_and(|p| p.at.y < f.level);
        sparks(ctx, &u, if below { 2 } else { 1 });
        set(ctx, &self.water, &u);
        see_through(true);
        model(ctx, &w.water, &[]);
        see_through(false);
        sparks(ctx, &u, if below { 1 } else { 2 });

        if f.pov.is_none() {
            u.extra.x = 1.0;
            set(ctx, &self.glass, &u);
            model(ctx, &self.square, &[]);
        }
        u.extra = vec4(0.0, 0.0, 1.0, 0.0);
        set(ctx, &self.solid, &u);
        model(ctx, &self.fittings, &shadow);
        u.extra = Vec4::ZERO;
        sparks(ctx, &u, 3);
        if let Some(p) = f.pov {
            if p.buried > 0.01 {
                u.extra = sun;
                set(ctx, &self.tunnel, &u);
                model(ctx, &self.square, &[]);
            }
            u.extra = vec4(p.open, 0.0, 0.0, 0.0);
            set(ctx, &self.lids, &u);
            model(ctx, &self.square, &[]);
        }
        ctx.end_render_pass();
        if let Some((_, picture, _, _)) = self.small {
            ctx.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
            ctx.apply_pipeline(&self.copy);
            model(ctx, &self.square, &[picture]);
            ctx.end_render_pass();
        }
    }

    /// Draw one plant or animal by itself, slowly turning, in even light.
    pub fn portrait(&mut self, ctx: &mut dyn RenderingBackend, (w, h): (f32, f32), k: f32, p: &Portrait) {
        let kind = match PAGES[p.page].who {
            Who::Animal(kind) => Some([Kind::Krill, Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch].iter().position(|o| *o == kind).unwrap()),
            _ => None,
        };
        if kind.is_none() && self.sitter.as_ref().is_none_or(|s| s.0 != p.page) {
            if let Some((_, m, ..)) = self.sitter.take() {
                ctx.delete_buffer(m.vb);
                ctx.delete_buffer(m.ib);
            }
            let mesh = models::portrait(PAGES[p.page].who);
            let at = || mesh.v.iter().map(|v| Vec3::from(v.root) + Vec3::from(v.pos));
            let (tall, reach) = (at().map(|p| p.y).fold(0.0, f32::max), at().map(|p| p.x.hypot(p.z)).fold(0.0, f32::max));
            self.sitter = Some((p.page, upload(ctx, &mesh), tall, reach));
        }
        let turn = 0.6 + p.time * 0.35;
        let round = macroquad::math::Mat3::from_rotation_y(turn);
        let (s, c) = 0.36f32.sin_cos();
        let (view, right, up) = (round * vec3(0.0, s, c), round * Vec3::X, round * vec3(0.0, c, -s));
        let aspect = p.rect[2] / p.rect[3];
        // The middle of what is drawn, and how much must fit above and beside it.
        let (mid, tall, wide) = match (kind, &self.sitter) {
            (None, Some((_, _, tall, reach))) => (tall * 0.5, tall * 0.5 * c + reach * s * 0.85, *reach),
            (Some(1), _) => (0.16, 0.42, 0.74),
            (Some(0), _) => (0.0, 0.46, 0.76),
            (Some(4), _) => (0.26, 0.56, 0.74),
            (Some(5), _) => (0.02, 0.36, 0.66),
            _ => (0.10, 0.44, 0.74),
        };
        let half = tall.max(wide / aspect) * 1.08;
        let (zx, zy) = (1.0 / (half * aspect), 1.0 / half);
        let rows = |x: Vec4, y: Vec4, z: Vec4| Mat4::from_cols(x, y, z, vec4(0.0, 0.0, 0.0, 1.0)).transpose();
        let zero = Vec4::ZERO;
        let u = Uniforms {
            vp: rows((right * zx).extend(0.0), (up * zy).extend(-mid * c * zy), (-view * 0.4).extend(0.0)),
            // Nothing stands between it and the light.
            lvp: rows(zero, zero, vec4(0.0, 0.0, 0.0, -1.0)),
            light: (round * vec3(-0.45, 0.75, 0.50)).normalize().extend(1.0),
            lamp: vec4(1.0, 1.0, 1.0, 1.0),
            sky: zero,
            gnd: vec4(0.0, 0.0, 0.0, p.time),
            view: view.extend(2.0 * half / (p.rect[3] * k)),
            right: right.extend(0.0),
            up: up.extend(0.0),
            // Far below, so that it is seen dry.
            water: vec4(-9.0, 0.0, 0.0, 0.0),
            season: zero,
            grow: vec4(1.0, 1.0, 1.0, 1.0),
            grow2: vec4(1.1, 1.1, 0.0, 0.0),
            cam: vec4(0.0, 0.0, zx, zy),
            extra: vec4(0.0, 0.0, 0.0, !p.known as u8 as f32),
            soil: zero,
            eye: zero,
            head: zero,
            ripples: [vec4(9.0, 9.0, 0.0, 0.0); 8],
            flies: [zero; 6],
        };
        ctx.begin_default_pass(PassAction::Clear { color: None, depth: Some(1.0), stencil: None });
        let [x, y, pw, ph] = p.rect.map(|v| v * k);
        ctx.apply_viewport(x as i32, (h - y - ph) as i32, pw as i32, ph as i32);
        debug_assert!(x + pw <= w + 1.0);
        if let (Some(n), Some(coat)) = (kind, &p.coat) {
            let (m, b) = &self.creatures[n];
            let one = Creature {
                pos: [0.0, 0.0, 0.0, coat.size],
                dir: [1.0, 0.0, 0.0, p.time * 0.5],
                tint: [0.0, [0.0, 1.0, 2.5, 4.0, 6.0, 8.0][n], [0.0, 0.0, 0.7, 0.0, 1.0, 0.0][n], 0.0],
                look: coat.packed(),
            };
            ctx.buffer_update(*b, BufferSource::slice(&[one]));
            ctx.apply_pipeline(&self.creature);
            ctx.apply_uniforms(UniformsSource::table(&u));
            ctx.apply_bindings_from_slice(&[m.vb, *b], m.ib, &[self.shadow_map]);
            ctx.draw(0, m.n, 1);
        } else if let Some((_, m, ..)) = &self.sitter {
            ctx.apply_pipeline(&self.solid);
            ctx.apply_uniforms(UniformsSource::table(&u));
            ctx.apply_bindings_from_slice(&[m.vb], m.ib, &[self.shadow_map]);
            ctx.draw(0, m.n, 1);
        }
        ctx.end_render_pass();
    }

    /// Draw the panel's shapes on top, in order.
    pub fn shapes(&mut self, ctx: &mut dyn RenderingBackend, (w, h): (f32, f32), shapes: &[Shape]) {
        let n = shapes.len().min(MAX_SHAPES);
        if n == 0 {
            return;
        }
        ctx.buffer_update(self.shapes, BufferSource::slice(&shapes[..n]));
        ctx.begin_default_pass(PassAction::Nothing);
        ctx.apply_pipeline(&self.shape);
        ctx.apply_uniforms(UniformsSource::table(&vec4(1.0 / w, 1.0 / h, 0.0, 0.0)));
        ctx.apply_bindings_from_slice(&[self.square.vb, self.shapes], self.square.ib, &[]);
        ctx.draw(0, 6, n as i32);
        ctx.end_render_pass();
    }
}
