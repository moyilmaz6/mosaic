use std::collections::HashSet;
use std::f32::consts::PI;
use std::num::NonZeroU64;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use bytemuck::{Pod, Zeroable};
use tessera::{END_LAST, LinePoint, ModelRow, VolumeCorner};
use wgpu::util::DeviceExt;

use crate::landmarks::{Covered, Stretch};
use crate::light::{COVER_SIDE, SHADOW_SIDE};
use crate::model::{ModelData, ModelVertex};
use crate::style::Rgb;
use crate::text::Text;

pub(crate) const SAMPLES: u32 = 4;
pub(crate) const CLASSES: usize = tessera::MAX_CLASSES;
const DISC: u32 = 8;
const TEMPLATE_LEN: u32 = 6 + DISC * 3;
const POINT: u64 = size_of::<LinePoint>() as u64;
const ERRORS: usize = 16;
const SPRITE: u64 = size_of::<Sprite>() as u64;
const CORNER: u64 = size_of::<VolumeCorner>() as u64;
const ROW: u64 = size_of::<ModelRow>() as u64;
pub(crate) const OWN_SIDE: u32 = 2048;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
pub(crate) const COVER: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const CLOUD_MAP: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
const CLOUD_SIDE: u32 = 768;

pub(crate) type Palette = [[f32; 4]; CLASSES];
pub(crate) type Paints = [[[f32; 4]; 3]; CLASSES];
pub(crate) type Tints = [[f32; 4]; 2 * CLASSES];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Globals {
    pub centre: [u32; 4],
    pub frame: [f32; 4],
    pub screen: [f32; 4],
    pub pixels: [f32; 4],
    pub tilt: [f32; 4],
    pub sun: [f32; 4],
    pub shadow_x: [f32; 4],
    pub shadow_y: [f32; 4],
    pub shadow_z: [f32; 4],
    // The haze colour in the target's space; its strength at the far edge of a tilted view, 0 for none.
    pub haze: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct DrawUniform {
    pub origin: [u32; 4],
    // A model draw's size, 1 to face the screen, 1 to be lit as a landmark, 1 to be hazed. The glows' device pixels per size, fade progress and gamma.
    pub cap: [f32; 4],
    pub clip: [f32; 4],
    // A model draw's colour, multiplying the model's own.
    pub tint: [f32; 4],
    // A floodlit model draw's light in the target's space, and the model's top in its own units.
    pub flood: [f32; 4],
    // Placed models' shadow reach as view depths: whole within; gone beyond; the tile's least; 0. Zeros: no limit.
    pub reach: [f32; 4],
}

impl DrawUniform {
    fn clipped(&self) -> bool {
        self.clip[2] > 0.0
    }

    fn in_reach(&self) -> bool {
        self.reach[1] <= 0.0 || self.reach[2] < self.reach[1]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Shading {
    pub depth: [f32; 4], // the depth tint in linear rgb; the strength
    pub shape: [f32; 4], // exaggeration E; 1 / DEPTH_HALF_M; gamma; the seabed's share of the shading
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Lighting {
    pub sun: [f32; 4],          // the sun's light in linear rgb, normalised; 0
    pub sky: [f32; 4],          // the sky's light in linear rgb, normalised; 0
    pub cover_x: [f32; 4],      // the cover map's u row
    pub cover_y: [f32; 4],      // the cover map's v row
    pub shape: [f32; 4],        // occlusion; gamma; 0; 0
    pub landmark_sun: [f32; 4], // `sun` on a landmark model's own surface, from `landmark_shadow`
    pub landmark_sky: [f32; 4], // `sky` on a landmark model's own surface, from `landmark_shadow`
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Sky {
    pub stars: [f32; 4],  // star colour in the target's space; σ in device pixels
    pub glow: [f32; 4],   // glow colour in the target's space; width, a fraction of the radius
    pub world: [f32; 4],  // cos lon, sin lon, sin lat, cos lat of the view's centre
    pub fade: [f32; 4],   // the glow's strength at the edge; 0; 0; 0
    pub clouds: [f32; 4], // cloud colour in the target's space; strength
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Sprite {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub rect: [u16; 4],
    pub opacity: f32,
    pub texture: u32,
    // Alpha 0 draws the picture as given; otherwise its alpha in this colour.
    pub tint: [f32; 4],
    // Where the picture's x and y axes go on screen, per unit of `size`, about `pivot`, a point from the top left.
    pub axes: [f32; 4],
    pub pivot: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct GlowRow {
    pub at: [u32; 2],
    pub colour: [f32; 4],
    pub size: f32,
    // Where its fade starts and ends.
    pub brightness: [f32; 2],
}

pub(crate) struct GlowRows {
    rows: wgpu::Buffer,
    count: u32,
}

// What draws over the map's layers: the first `icons` sprites, then the text, then the other sprites.
pub(crate) struct Overlay<'a> {
    pub sprites: &'a [Sprite],
    pub icons: usize,
    pub text: Option<&'a Text>,
}

pub(crate) struct Mesh {
    corners: wgpu::Buffer,
    classes: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

pub(crate) struct Lines {
    points: wgpu::Buffer,
    pub runs: Vec<Run>,
    stretches: Vec<Stretch>,
}

impl Lines {
    // The run's points less the stretches hidden under the landmarks drawn, as ranges of points.
    pub(crate) fn shown(
        &self,
        run: Run,
        drawn: &HashSet<u64>,
        under_landmark: &[bool],
        mut each: impl FnMut(Range<u32>),
    ) {
        let end = run.first + run.count;
        let mut open = run.first;
        let hidden = self.stretches.iter().filter(|s| {
            s.points.start >= run.first && s.points.end <= end && s.hidden(drawn, under_landmark)
        });
        for s in hidden {
            if s.points.start > open {
                each(open..s.points.start);
            }
            open = open.max(s.points.end);
        }
        if end > open {
            each(open..end);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    pub level: i16,
    first: u32,
    count: u32,
}

// A volume tile's corners, read as roofs through its indices and as walls from each corner to the next.
// The kept pieces come first, then each group a landmark covers, drawn only while that landmark is not.
pub(crate) struct Volumes {
    corners: wgpu::Buffer,
    indices: Option<wgpu::Buffer>,
    roof: u32,
    count: u32,
    pub triangles: u64,
    groups: Vec<Covered>,
}

impl Volumes {
    // Its triangles less the groups of the landmarks drawn.
    pub(crate) fn shown_triangles(&self, drawn: &HashSet<u64>) -> u64 {
        let hidden: u64 = self
            .groups
            .iter()
            .filter(|g| g.hidden(drawn))
            .map(|g| g.triangles)
            .sum();
        self.triangles - hidden
    }

    // The kept prefix and each group not hidden, as ranges of one part, neighbours merged.
    fn shown(
        &self,
        drawn: &HashSet<u64>,
        total: u32,
        part: impl Fn(&Covered) -> Range<u32>,
        mut each: impl FnMut(Range<u32>),
    ) {
        let mut open = 0..self.groups.first().map_or(total, |g| part(g).start);
        for g in self.groups.iter().filter(|g| !g.hidden(drawn)) {
            let r = part(g);
            if r.start == open.end {
                open.end = r.end;
            } else {
                if !open.is_empty() {
                    each(open);
                }
                open = r;
            }
        }
        if !open.is_empty() {
            each(open);
        }
    }
}

pub(crate) struct Rows {
    rows: wgpu::Buffer,
    pub runs: Vec<ModelRun>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ModelRun {
    pub model: u32,
    pub first: u32,
    pub count: u32,
}

pub(crate) struct ModelMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    // The highest point above the model's base, in the model's units.
    pub top: f32,
}

// A tile's heights over `base`, sampled by the relief pass; `bytes` is what the texture holds.
pub(crate) struct Relief {
    group: wgpu::BindGroup,
    texture: wgpu::Texture,
    pub base: f32,
    pub bytes: u64,
}

impl Drop for Relief {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

impl ModelMesh {
    pub(crate) fn triangles(&self) -> u64 {
        u64::from(self.count / 3)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pipe {
    Cap,
    Tile,
    // A shape filled with a colour that may be translucent: a circle marker.
    Mark,
    Edge,
    Line,
    Shade,
    Roof,
    Wall,
    Model,
    // A model lit from below by its floodlight.
    Floodlit,
    Relief,
    Glows,
    Sky(SkyPass),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SkyPass {
    Stars,
    Glow,
    Haze,
    Clouds,
}

impl Pipe {
    fn shadowed(self) -> bool {
        matches!(self, Pipe::Shade) || self.casts()
    }

    fn casts(self) -> bool {
        matches!(self, Pipe::Wall) || self.covers()
    }

    fn ground(self) -> bool {
        !matches!(self, Pipe::Glows | Pipe::Sky(SkyPass::Glow)) && !self.casts()
    }

    fn covers(self) -> bool {
        matches!(self, Pipe::Roof | Pipe::Model | Pipe::Floodlit)
    }
}

pub(crate) enum Geometry<'a> {
    Mesh(&'a Mesh),
    Run(&'a Lines, Run, &'a HashSet<u64>, &'a [bool]),
    Roofs(&'a Volumes, &'a HashSet<u64>),
    Walls(&'a Volumes, &'a HashSet<u64>),
    Model(&'a ModelMesh, &'a Rows, ModelRun),
    Relief(&'a Mesh, &'a Relief),
    Glows(&'a GlowRows),
    Screen,
}

// One pipeline built twice: for whole draws, and for parents kept to some quadrants, the only one that discards.
pub(crate) struct Clippable([wgpu::RenderPipeline; 2]);

impl Clippable {
    fn new(make: impl Fn(bool) -> wgpu::RenderPipeline) -> Self {
        Self([make(false), make(true)])
    }

    fn get(&self, clipped: bool) -> &wgpu::RenderPipeline {
        &self.0[usize::from(clipped)]
    }
}

fn topology(entry: &str) -> wgpu::PrimitiveTopology {
    match entry.starts_with("wall") {
        true => wgpu::PrimitiveTopology::TriangleStrip,
        false => wgpu::PrimitiveTopology::TriangleList,
    }
}

fn clipping(clipped: bool) -> wgpu::PipelineCompilationOptions<'static> {
    wgpu::PipelineCompilationOptions {
        constants: if clipped { &[("CLIPPED", 1.0)] } else { &[] },
        ..Default::default()
    }
}

pub(crate) struct DrawCall<'a> {
    pub pipe: Pipe,
    // `None` for the ground shade, which reads no table; the shading for relief, the sky for the sky.
    pub paint: Option<&'a wgpu::BindGroup>,
    pub geometry: Geometry<'a>,
    pub uniform: DrawUniform,
}

pub(crate) struct Table {
    buffer: wgpu::Buffer,
    pub group: wgpu::BindGroup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableKind {
    Palette,
    Paints,
    Tints,
    Shading,
    Sky,
}

struct Targets {
    size: [u32; 2],
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

struct LightMaps {
    shadow: wgpu::TextureView,
    cover: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub(crate) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    tile: Clippable,
    cap: Clippable,
    edge: Clippable,
    line: Clippable,
    mark: wgpu::RenderPipeline,
    shade: Clippable,
    roof: Clippable,
    wall: Clippable,
    model: Clippable,
    floodlit: Clippable,
    roof_cast: wgpu::RenderPipeline,
    wall_cast: wgpu::RenderPipeline,
    model_cast: wgpu::RenderPipeline,
    roof_cover: wgpu::RenderPipeline,
    model_cover: wgpu::RenderPipeline,
    relief: Clippable,
    glows: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    haze: wgpu::RenderPipeline,
    clouds: wgpu::RenderPipeline,
    cloud_bake: wgpu::RenderPipeline,
    face_layout: wgpu::BindGroupLayout,
    cloud_layout: wgpu::BindGroupLayout,
    cloud_sampler: wgpu::Sampler,
    cloud_map: Option<wgpu::BindGroup>,
    template: wgpu::Buffer,
    template_indices: wgpu::Buffer,
    wall_template: wgpu::Buffer,
    globals: wgpu::Buffer,
    draws: wgpu::Buffer,
    stride: u64,
    frame_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    palette_layout: wgpu::BindGroupLayout,
    paints_layout: wgpu::BindGroupLayout,
    tints_layout: wgpu::BindGroupLayout,
    shading_layout: wgpu::BindGroupLayout,
    sky_layout: wgpu::BindGroupLayout,
    relief_layout: wgpu::BindGroupLayout,
    relief_sampler: wgpu::Sampler,
    nothing: wgpu::BindGroup,
    light_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    cover_sampler: wgpu::Sampler,
    lighting: wgpu::Buffer,
    lighting_group: wgpu::BindGroup,
    light_maps: Option<LightMaps>,
    transient: bool,
    targets: Option<Targets>,
    uniforms: Vec<u8>,
    errors: Arc<Mutex<Vec<String>>>,
    sprites: Sprites,
}

struct Sprites {
    pipeline: wgpu::RenderPipeline,
    quad: wgpu::Buffer,
    instances: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    atlas: wgpu::Texture,
    own: wgpu::Texture,
    group: wgpu::BindGroup,
}

impl Gpu {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Gpu {
        let errors = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&errors);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let text = error.to_string();
            let lines: Vec<&str> = text
                .lines()
                .map(|l| l.trim().trim_start_matches("- "))
                .filter(|l| !l.is_empty() && *l != "Caused by:")
                .collect();
            let line = lines.join(": ");
            let mut errors = sink.lock().unwrap_or_else(PoisonError::into_inner);
            if errors.len() < ERRORS && !errors.contains(&line) {
                errors.push(line);
            }
        }));
        let uniform =
            |binding: u32, size: usize, dynamic: bool, visibility| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: dynamic,
                    min_binding_size: NonZeroU64::new(size as u64),
                },
                count: None,
            };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let vertex = wgpu::ShaderStages::VERTEX;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic frame"),
            entries: &[
                uniform(0, size_of::<Globals>(), false, both),
                uniform(1, size_of::<DrawUniform>(), true, both),
            ],
        });
        let table_layout = |binding: u32, size: usize, visibility| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("mosaic table"),
                entries: &[uniform(binding, size, false, visibility)],
            })
        };
        let palette_layout = table_layout(0, size_of::<Palette>(), vertex);
        let paints_layout = table_layout(1, size_of::<Paints>(), vertex);
        let tints_layout = table_layout(5, size_of::<Tints>(), vertex);
        let shading_layout = table_layout(6, size_of::<Shading>(), fragment);
        let sky_layout = table_layout(7, size_of::<Sky>(), fragment);
        let nothing_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic nothing"),
            entries: &[],
        });
        let nothing = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic nothing"),
            layout: &nothing_layout,
            entries: &[],
        });
        let picture = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let filtering = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic light"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                picture(4),
                filtering(5),
                uniform(6, size_of::<Lighting>(), false, both),
            ],
        });
        let lighting_layout = table_layout(6, size_of::<Lighting>(), vertex);
        let layout = |groups: &[&wgpu::BindGroupLayout]| {
            let groups: Vec<Option<&wgpu::BindGroupLayout>> = [&frame_layout]
                .into_iter()
                .chain(groups.iter().copied())
                .map(Some)
                .collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("mosaic"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let (shapes, strokes) = (layout(&[&palette_layout]), layout(&[&paints_layout]));
        let tinted = layout(&[&tints_layout]);
        let shaded_volumes = layout(&[&tints_layout, &light_layout]);
        let bare = layout(&[&nothing_layout]);
        let shaded_bare = layout(&[&nothing_layout, &light_layout]);
        let covered_volumes = layout(&[&tints_layout, &lighting_layout]);
        let covered_models = layout(&[&nothing_layout, &lighting_layout]);
        let relief_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic relief"),
            entries: &[picture(2), filtering(3)],
        });
        let lit_ground = layout(&[&shading_layout, &relief_layout]);
        let sky = layout(&[&sky_layout]);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mosaic"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let corner = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Uint16x2],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![1 => Uint32],
            }),
        ];
        let segment = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 12,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: POINT,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Uint16x2, 2 => Uint32, 3 => Uint32],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: POINT,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![4 => Uint16x2, 5 => Uint32, 6 => Uint32],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: POINT,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![7 => Uint16x2],
            }),
        ];
        let pipeline = |entry: &str, stroke: bool, clipped: bool, translucent: bool| {
            let (layout, buffers, fragment): (_, &[_], _) = match stroke {
                false => (&shapes, &corner, "fill"),
                true => (&strokes, &segment, "stroke"),
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: (!stroke).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: depth(Depth::Ground),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    alpha_to_coverage_enabled: stroke,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: clipping(clipped),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: (stroke || translucent).then_some(wgpu::BlendState {
                            color: match translucent {
                                true => wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::SrcAlpha,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                false => wgpu::BlendComponent::REPLACE,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let volume_corner = |first: u32| {
            [
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint16x2,
                    offset: 0,
                    shader_location: first,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint16x2,
                    offset: 4,
                    shader_location: first + 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint16x2,
                    offset: 8,
                    shader_location: first + 2,
                },
            ]
        };
        let (roof_corner, wall_a, wall_b) = (volume_corner(0), volume_corner(1), volume_corner(4));
        let roof_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: CORNER,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &roof_corner,
        })];
        let wall_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: CORNER,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wall_a,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: CORNER,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wall_b[..2],
            }),
        ];
        let model_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<ModelVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: ROW,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![3 => Uint16x2, 4 => Uint16x2],
            }),
        ];
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let shade_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: blend.alpha,
        };
        let shaded = |entry: &str,
                      layout: &wgpu::PipelineLayout,
                      buffers: &[Option<wgpu::VertexBufferLayout>],
                      front_face: wgpu::FrontFace,
                      clipped: bool| {
            let ground = entry == "shade";
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: topology(entry),
                    front_face,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: depth(match ground {
                    true => Depth::Ground,
                    false => Depth::Raised,
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(match entry {
                        "shade" => "darken",
                        "model_lit" => "floodlit",
                        _ => "shaded",
                    }),
                    compilation_options: clipping(clipped),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: ground.then_some(shade_blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let cast = |entry: &str,
                    layout: &wgpu::PipelineLayout,
                    buffers: &[Option<wgpu::VertexBufferLayout>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: topology(entry),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: SHADOW,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        let highest = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let cover = |entry: &str,
                     layout: &wgpu::PipelineLayout,
                     buffers: &[Option<wgpu::VertexBufferLayout>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("cover_height"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COVER,
                        blend: Some(wgpu::BlendState {
                            color: highest,
                            alpha: highest,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let cw = wgpu::FrontFace::Cw;
        let shade = Clippable::new(|c| shaded("shade", &shaded_bare, &corner, cw, c));
        let roof = Clippable::new(|c| shaded("roof", &shaded_volumes, &roof_buffers, cw, c));
        let wall = Clippable::new(|c| shaded("wall", &shaded_volumes, &wall_buffers, cw, c));
        let ccw = wgpu::FrontFace::Ccw;
        let model = Clippable::new(|c| shaded("model", &shaded_bare, &model_buffers, ccw, c));
        let floodlit =
            Clippable::new(|c| shaded("model_lit", &shaded_bare, &model_buffers, ccw, c));
        let roof_cast = cast("roof_cast", &tinted, &roof_buffers);
        let wall_cast = cast("wall_cast", &tinted, &wall_buffers);
        let model_cast = cast("model_cast", &bare, &model_buffers);
        let roof_cover = cover("roof_cover", &covered_volumes, &roof_buffers);
        let model_cover = cover("model_cover", &covered_models, &model_buffers);
        let cover_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mosaic cover"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lighting = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mosaic lighting"),
            size: size_of::<Lighting>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lighting_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic lighting"),
            layout: &lighting_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 6,
                resource: lighting.as_entire_binding(),
            }],
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mosaic shadow"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let relief_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mosaic heights"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let multiply = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Src,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: blend.alpha,
        };
        let blended = |label: &str,
                       layout: &wgpu::PipelineLayout,
                       vertex: &str,
                       buffers: &[Option<wgpu::VertexBufferLayout>],
                       fragment: &str,
                       blend: wgpu::BlendState,
                       on: Depth,
                       clipped: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: (!buffers.is_empty()).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: depth(on),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: clipping(clipped),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let relief = Clippable::new(|c| {
            blended(
                "relief",
                &lit_ground,
                "relief",
                &corner,
                "relief_light",
                multiply,
                Depth::Ground,
                c,
            )
        });
        let glow_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<GlowRow>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Uint32x2, 2 => Float32x4, 3 => Float32, 4 => Float32x2],
            }),
        ];
        let over = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: blend.alpha,
        };
        let glows = blended(
            "glows",
            &bare,
            "glow_point",
            &glow_buffers,
            "glow_light",
            over,
            Depth::Over,
            false,
        );
        let space = |entry: &str, on| blended(entry, &sky, "sky", &[], entry, blend, on, false);
        let stars = space("stars", Depth::Ground);
        let glow = space("glow", Depth::Over);
        let haze = space("haze", Depth::Ground);
        let cloud_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic clouds"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                filtering(8),
            ],
        });
        let clouds = blended(
            "clouds",
            &layout(&[&sky_layout, &cloud_layout]),
            "sky",
            &[],
            "clouds",
            over,
            Depth::Ground,
            false,
        );
        let face_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic cube face"),
            entries: &[uniform(2, size_of::<[f32; 4]>(), true, fragment)],
        });
        let baking = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mosaic cloud bake"),
            bind_group_layouts: &[Some(&face_layout)],
            immediate_size: 0,
        });
        let cloud_bake = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cloud_bake"),
            layout: Some(&baking),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("cloud_bake"),
                compilation_options: Default::default(),
                targets: &[Some(CLOUD_MAP.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let cloud_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mosaic clouds"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let sprite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic sprites"),
            entries: &[picture(2), picture(3)],
        });
        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite"),
            layout: Some(&layout(&[&sprite_layout])),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("sprite"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 8,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: SPRITE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            1 => Float32x2,
                            2 => Float32x2,
                            3 => Uint16x4,
                            4 => Float32,
                            5 => Uint32,
                            6 => Float32x4,
                            7 => Float32x4,
                            8 => Float32x2,
                        ],
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: depth(Depth::Over),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("picture"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sprite_format = match format.is_srgb() {
            true => wgpu::TextureFormat::Rgba8UnormSrgb,
            false => wgpu::TextureFormat::Rgba8Unorm,
        };
        let atlas = picture_texture(device, sprite_format, 1);
        let own = picture_texture(device, sprite_format, 1);
        let sprites = Sprites {
            pipeline: sprite_pipeline,
            quad: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mosaic quad"),
                contents: bytemuck::cast_slice(&[
                    [0.0f32, 0.0],
                    [1.0, 0.0],
                    [0.0, 1.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                ]),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            instances: instance_buffer(device, 64),
            group: sprite_group(device, &sprite_layout, &atlas, &own),
            layout: sprite_layout,
            format: sprite_format,
            atlas,
            own,
        };
        let (corners, indices) = capsule();
        let template = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mosaic capsule"),
            contents: bytemuck::cast_slice(&corners),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let template_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mosaic capsule indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let wall_template = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mosaic wall"),
            contents: bytemuck::cast_slice(&[[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mosaic globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let stride = u64::from(device.limits().min_uniform_buffer_offset_alignment)
            .max(size_of::<DrawUniform>() as u64);
        let draws = draw_buffer(device, stride, 64);
        let frame_group = frame_group(device, &frame_layout, &globals, &draws);
        Gpu {
            device: device.clone(),
            queue: queue.clone(),
            format,
            tile: Clippable::new(|c| pipeline("tile", false, c, false)),
            cap: Clippable::new(|c| pipeline("cap", false, c, false)),
            edge: Clippable::new(|c| pipeline("edge", true, c, false)),
            line: Clippable::new(|c| pipeline("line", true, c, false)),
            mark: pipeline("tile", false, false, true),
            shade,
            roof,
            wall,
            model,
            floodlit,
            roof_cast,
            wall_cast,
            model_cast,
            roof_cover,
            model_cover,
            relief,
            glows,
            stars,
            glow,
            haze,
            clouds,
            cloud_bake,
            face_layout,
            cloud_layout,
            cloud_sampler,
            cloud_map: None,
            template,
            template_indices,
            wall_template,
            globals,
            draws,
            stride,
            frame_layout,
            frame_group,
            palette_layout,
            paints_layout,
            tints_layout,
            shading_layout,
            sky_layout,
            relief_layout,
            relief_sampler,
            nothing,
            light_layout,
            shadow_sampler,
            cover_sampler,
            lighting,
            lighting_group,
            light_maps: None,
            transient: device.adapter_info().transient_saves_memory == Some(true),
            targets: None,
            uniforms: Vec::new(),
            errors,
            sprites,
        }
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub(crate) fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    // The power that takes linear light to the target's values: 1 on an sRGB target, else 1 / 2.2.
    pub(crate) fn gamma(&self) -> f32 {
        match self.format.is_srgb() {
            true => 1.0,
            false => 1.0 / 2.2,
        }
    }

    pub(crate) fn frame_layout(&self) -> &wgpu::BindGroupLayout {
        &self.frame_layout
    }

    pub(crate) fn set_atlas(&mut self, side: u32, pictures: &[([u16; 4], &[u8])]) {
        let s = &mut self.sprites;
        s.atlas = picture_texture(&self.device, s.format, side);
        for (rect, pixels) in pictures {
            self.write_picture(false, *rect, pixels);
        }
        self.regroup_sprites();
    }

    pub(crate) fn write_own(&mut self, rect: [u16; 4], pixels: &[u8]) {
        if self.sprites.own.width() != OWN_SIDE {
            self.sprites.own = picture_texture(&self.device, self.sprites.format, OWN_SIDE);
            self.regroup_sprites();
        }
        self.write_picture(true, rect, pixels);
    }

    fn write_picture(&self, own: bool, rect: [u16; 4], pixels: &[u8]) {
        let [x, y, w, h] = rect.map(u32::from);
        let texture = if own {
            &self.sprites.own
        } else {
            &self.sprites.atlas
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    fn regroup_sprites(&mut self) {
        let s = &mut self.sprites;
        s.group = sprite_group(&self.device, &s.layout, &s.atlas, &s.own);
    }

    // The device's distinct errors since the last call, at most `ERRORS`, each on one line.
    pub(crate) fn errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn mesh(&self, corners: &[[u16; 2]], classes: &[u32], indices: &[u32]) -> Mesh {
        Mesh {
            corners: self.buffer(bytemuck::cast_slice(corners), wgpu::BufferUsages::VERTEX),
            classes: self.buffer(bytemuck::cast_slice(classes), wgpu::BufferUsages::VERTEX),
            indices: self.buffer(bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX),
            count: indices.len() as u32,
        }
    }

    pub(crate) fn volumes(
        &self,
        corners: &[VolumeCorner],
        indices: &[u32],
        groups: Vec<Covered>,
    ) -> Volumes {
        let walls = corners.iter().filter(|c| c.wall == 1).count() as u64;
        Volumes {
            corners: self.buffer(bytemuck::cast_slice(corners), wgpu::BufferUsages::VERTEX),
            indices: (!indices.is_empty())
                .then(|| self.buffer(bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX)),
            roof: indices.len() as u32,
            count: corners.len() as u32,
            triangles: indices.len() as u64 / 3 + 2 * walls,
            groups,
        }
    }

    // `rows` sorted by model, as a tile holds them.
    pub(crate) fn rows(&self, rows: &[ModelRow]) -> Rows {
        let mut runs: Vec<ModelRun> = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            match runs.last_mut() {
                Some(run) if run.model == r.model => run.count += 1,
                _ => runs.push(ModelRun {
                    model: r.model,
                    first: i as u32,
                    count: 1,
                }),
            }
        }
        Rows {
            rows: self.buffer(bytemuck::cast_slice(rows), wgpu::BufferUsages::VERTEX),
            runs,
        }
    }

    // Written over `held` when they fit there; `None` for no rows.
    pub(crate) fn glows(&self, held: Option<GlowRows>, rows: &[GlowRow]) -> Option<GlowRows> {
        if rows.is_empty() {
            return None;
        }
        let bytes = bytemuck::cast_slice(rows);
        let count = rows.len() as u32;
        if let Some(held) = held
            && bytes.len() as u64 <= held.rows.size()
        {
            self.queue.write_buffer(&held.rows, 0, bytes);
            return Some(GlowRows { count, ..held });
        }
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        Some(GlowRows {
            rows: self.buffer(bytes, usage),
            count,
        })
    }

    pub(crate) fn model(&self, data: &ModelData) -> ModelMesh {
        let top = data
            .vertices
            .iter()
            .fold(f32::MIN_POSITIVE, |top, v| top.max(v.position[1]));
        ModelMesh {
            vertices: self.buffer(
                bytemuck::cast_slice(&data.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: self.buffer(
                bytemuck::cast_slice(&data.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: data.indices.len() as u32,
            top,
        }
    }

    // Sorted by level. Each point draws the segment that ends at it, or its line's start, so the buffer holds one point before the first and one after the last.
    pub(crate) fn lines(&self, points: &[LinePoint], stretches: Vec<Stretch>) -> Lines {
        let mut runs: Vec<Run> = Vec::new();
        for (i, p) in points.iter().enumerate() {
            match runs.last_mut() {
                Some(run) if run.level == p.level => run.count += 1,
                _ => runs.push(Run {
                    level: p.level,
                    first: i as u32,
                    count: 1,
                }),
            }
        }
        let before = LinePoint {
            end: END_LAST,
            ..LinePoint::default()
        };
        let padded: Vec<LinePoint> = std::iter::once(before)
            .chain(points.iter().copied())
            .chain([LinePoint::default()])
            .collect();
        Lines {
            points: self.buffer(bytemuck::cast_slice(&padded), wgpu::BufferUsages::VERTEX),
            runs,
            stretches,
        }
    }

    pub(crate) fn table(&self, kind: TableKind) -> Table {
        let (size, layout, binding) = match kind {
            TableKind::Palette => (size_of::<Palette>(), &self.palette_layout, 0),
            TableKind::Paints => (size_of::<Paints>(), &self.paints_layout, 1),
            TableKind::Tints => (size_of::<Tints>(), &self.tints_layout, 5),
            TableKind::Shading => (size_of::<Shading>(), &self.shading_layout, 6),
            TableKind::Sky => (size_of::<Sky>(), &self.sky_layout, 7),
        };
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mosaic table"),
            size: size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic table"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }],
        });
        Table { buffer, group }
    }

    pub(crate) fn write<T: Pod>(&self, table: &Table, rows: &[T]) {
        self.queue
            .write_buffer(&table.buffer, 0, bytemuck::cast_slice(rows));
    }

    // An app's sRGB colour with straight alpha as the target format stores it.
    pub(crate) fn colour_bytes(&self, rgba: [u8; 4]) -> [f32; 4] {
        let [r, g, b, a] = rgba.map(|v| f32::from(v) / 255.0);
        let [r, g, b, _] = self.colour([r, g, b]);
        [r, g, b, a]
    }

    // An authored colour as the target format stores it.
    pub(crate) fn colour(&self, rgb: Rgb) -> [f32; 4] {
        let [r, g, b] = match self.format.is_srgb() {
            true => linear(rgb),
            false => rgb,
        };
        [r, g, b, 1.0]
    }

    // A tile's relief texture, `side` texels square, with the height its texels stand on.
    pub(crate) fn relief(&self, texels: &[u16], side: u32, base: f32) -> Relief {
        let size = wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mosaic heights"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 2),
                rows_per_image: Some(side),
            },
            size,
        );
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic heights"),
            layout: &self.relief_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.relief_sampler),
                },
            ],
        });
        Relief {
            group,
            texture,
            base,
            bytes: u64::from(side) * u64::from(side) * 2,
        }
    }

    // The shadow map and cover map are drawn first when `globals.sun` and `lighting` ask for them.
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        clear: [f32; 4],
        globals: &Globals,
        lighting: &Lighting,
        calls: &[DrawCall],
        overlay: Overlay,
    ) {
        let sprites = overlay.sprites;
        let shadowed = calls.iter().any(|c| c.pipe.shadowed());
        let casts = globals.sun[3] > 0.0;
        let covers = shadowed && lighting.shape[0] > 0.0;
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(self.make_targets(size));
        }
        if self.light_maps.is_none() && shadowed {
            self.light_maps = Some(self.make_light_maps());
        }
        let needed = self.stride * calls.len().max(1) as u64;
        if needed > self.draws.size() {
            let slots = needed.div_ceil(self.stride).next_power_of_two();
            self.draws = draw_buffer(&self.device, self.stride, slots);
            self.frame_group =
                frame_group(&self.device, &self.frame_layout, &self.globals, &self.draws);
        }
        self.uniforms.clear();
        for call in calls {
            let at = self.uniforms.len();
            self.uniforms
                .extend_from_slice(bytemuck::bytes_of(&call.uniform));
            self.uniforms.resize(at + self.stride as usize, 0);
        }
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(globals));
        self.queue
            .write_buffer(&self.lighting, 0, bytemuck::bytes_of(lighting));
        if !self.uniforms.is_empty() {
            self.queue.write_buffer(&self.draws, 0, &self.uniforms);
        }
        let bytes = SPRITE * sprites.len() as u64;
        if bytes > self.sprites.instances.size() {
            let count = (sprites.len() as u64).next_power_of_two();
            self.sprites.instances = instance_buffer(&self.device, count);
        }
        if !sprites.is_empty() {
            self.queue
                .write_buffer(&self.sprites.instances, 0, bytemuck::cast_slice(sprites));
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mosaic"),
            });
        let clouds = Pipe::Sky(SkyPass::Clouds);
        if self.cloud_map.is_none() && calls.iter().any(|c| c.pipe == clouds) {
            self.cloud_map = Some(self.bake_clouds(&mut encoder));
        }
        if casts && let Some(maps) = &self.light_maps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mosaic shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &maps.shadow,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pipe = None;
            for (i, call) in calls.iter().enumerate() {
                if !call.pipe.casts() || !call.uniform.in_reach() {
                    continue;
                }
                if pipe != Some(call.pipe) {
                    pipe = Some(call.pipe);
                    pass.set_pipeline(match call.pipe {
                        Pipe::Wall => &self.wall_cast,
                        Pipe::Model | Pipe::Floodlit => &self.model_cast,
                        _ => &self.roof_cast,
                    });
                }
                self.draw_call(&mut pass, i, call);
            }
        }
        if covers && let Some(maps) = &self.light_maps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mosaic cover"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &maps.cover,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pipe = None;
            for (i, call) in calls.iter().enumerate() {
                if !call.pipe.covers() || !call.uniform.in_reach() {
                    continue;
                }
                if pipe != Some(call.pipe) {
                    pipe = Some(call.pipe);
                    pass.set_pipeline(match call.pipe {
                        Pipe::Model | Pipe::Floodlit => &self.model_cover,
                        _ => &self.roof_cover,
                    });
                    pass.set_bind_group(2, &self.lighting_group, &[]);
                }
                self.draw_call(&mut pass, i, call);
            }
        }
        {
            let targets = self.targets.as_ref().expect("made above");
            let [r, g, b, a] = clear.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mosaic"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.colour,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [width, height] = size.map(|side| side as f32);
            let mut far = false;
            let mut pipe = None;
            for (i, call) in calls.iter().enumerate() {
                if far != call.pipe.ground() {
                    far = call.pipe.ground();
                    let nearest = if far { 0.0 } else { 1.0 };
                    pass.set_viewport(0.0, 0.0, width, height, 0.0, nearest);
                }
                let clipped = call.uniform.clipped();
                if pipe != Some((call.pipe, clipped)) {
                    pipe = Some((call.pipe, clipped));
                    pass.set_pipeline(match call.pipe {
                        Pipe::Cap => self.cap.get(clipped),
                        Pipe::Tile => self.tile.get(clipped),
                        Pipe::Mark => &self.mark,
                        Pipe::Edge => self.edge.get(clipped),
                        Pipe::Line => self.line.get(clipped),
                        Pipe::Shade => self.shade.get(clipped),
                        Pipe::Roof => self.roof.get(clipped),
                        Pipe::Wall => self.wall.get(clipped),
                        Pipe::Model => self.model.get(clipped),
                        Pipe::Floodlit => self.floodlit.get(clipped),
                        Pipe::Relief => self.relief.get(clipped),
                        Pipe::Glows => &self.glows,
                        Pipe::Sky(SkyPass::Stars) => &self.stars,
                        Pipe::Sky(SkyPass::Glow) => &self.glow,
                        Pipe::Sky(SkyPass::Haze) => &self.haze,
                        Pipe::Sky(SkyPass::Clouds) => &self.clouds,
                    });
                    if call.pipe.shadowed()
                        && let Some(maps) = &self.light_maps
                    {
                        pass.set_bind_group(2, &maps.group, &[]);
                    }
                    if call.pipe == clouds
                        && let Some(map) = &self.cloud_map
                    {
                        pass.set_bind_group(2, map, &[]);
                    }
                }
                self.draw_call(&mut pass, i, call);
            }
            pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
            let icons = overlay.icons.min(sprites.len());
            self.draw_sprites(&mut pass, 0, icons);
            if let Some(text) = overlay.text {
                text.draw(&mut pass, &self.frame_group);
            }
            self.draw_sprites(&mut pass, icons, sprites.len());
        }
        self.queue.submit([encoder.finish()]);
    }

    fn draw_call(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize, call: &DrawCall) {
        pass.set_bind_group(0, &self.frame_group, &[(slot as u64 * self.stride) as u32]);
        pass.set_bind_group(1, call.paint.unwrap_or(&self.nothing), &[]);
        match call.geometry {
            Geometry::Mesh(mesh) => draw_mesh(pass, mesh),
            Geometry::Run(lines, run, drawn, under_landmark) => {
                pass.set_vertex_buffer(0, self.template.slice(..));
                pass.set_index_buffer(self.template_indices.slice(..), wgpu::IndexFormat::Uint16);
                lines.shown(run, drawn, under_landmark, |r| {
                    let (a, b) = (u64::from(r.start), u64::from(r.end));
                    for (slot, k) in [(1, 0), (2, 1), (3, 2)] {
                        let view = lines.points.slice((a + k) * POINT..(b + k) * POINT);
                        pass.set_vertex_buffer(slot, view);
                    }
                    pass.draw_indexed(0..TEMPLATE_LEN, 0, 0..r.len() as u32);
                });
            }
            Geometry::Roofs(volumes, drawn) => {
                if let Some(indices) = &volumes.indices {
                    pass.set_vertex_buffer(0, volumes.corners.slice(..));
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    volumes.shown(
                        drawn,
                        volumes.roof,
                        |g| g.roof.clone(),
                        |r| {
                            pass.draw_indexed(r, 0, 0..1);
                        },
                    );
                }
            }
            Geometry::Walls(volumes, drawn) => {
                pass.set_vertex_buffer(0, self.wall_template.slice(..));
                volumes.shown(
                    drawn,
                    volumes.count,
                    |g| g.walls.clone(),
                    |r| {
                        if r.len() > 1 {
                            let (a, b) = (u64::from(r.start), u64::from(r.end));
                            pass.set_vertex_buffer(
                                1,
                                volumes.corners.slice(a * CORNER..(b - 1) * CORNER),
                            );
                            pass.set_vertex_buffer(
                                2,
                                volumes.corners.slice((a + 1) * CORNER..b * CORNER),
                            );
                            pass.draw(0..4, 0..r.len() as u32 - 1);
                        }
                    },
                );
            }
            Geometry::Model(mesh, rows, run) => {
                let (first, last) = (u64::from(run.first), u64::from(run.first + run.count));
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_vertex_buffer(1, rows.rows.slice(first * ROW..last * ROW));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..mesh.count, 0, 0..run.count);
            }
            Geometry::Relief(mesh, relief) => {
                pass.set_bind_group(2, &relief.group, &[]);
                draw_mesh(pass, mesh);
            }
            Geometry::Glows(glows) => {
                pass.set_vertex_buffer(0, self.sprites.quad.slice(..));
                pass.set_vertex_buffer(1, glows.rows.slice(..));
                pass.draw(0..6, 0..glows.count);
            }
            Geometry::Screen => pass.draw(0..3, 0..1),
        }
    }

    fn make_targets(&self, size: [u32; 2]) -> Targets {
        let usage = match self.transient {
            true => {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT
            }
            false => wgpu::TextureUsages::RENDER_ATTACHMENT,
        };
        let make = |label, format| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Targets {
            size,
            colour: make("mosaic multisampled", self.format),
            depth: make("mosaic depth", DEPTH),
        }
    }

    fn make_light_maps(&self) -> LightMaps {
        let map = |label, side, format| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let shadow = map("mosaic shadow", SHADOW_SIDE, SHADOW);
        let cover = map("mosaic cover", COVER_SIDE, COVER);
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic light"),
            layout: &self.light_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&cover),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.cover_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.lighting.as_entire_binding(),
                },
            ],
        });
        LightMaps {
            shadow,
            cover,
            group,
        }
    }

    fn bake_clouds(&self, encoder: &mut wgpu::CommandEncoder) -> wgpu::BindGroup {
        let levels = CLOUD_SIDE.ilog2() + 1;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mosaic clouds"),
            size: wgpu::Extent3d {
                width: CLOUD_SIDE,
                height: CLOUD_SIDE,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: CLOUD_MAP,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let stride = u64::from(self.device.limits().min_uniform_buffer_offset_alignment);
        let draws: Vec<(u32, u32)> = (0..levels)
            .flat_map(|level| (0..6).map(move |face| (level, face)))
            .collect();
        let mut faces = vec![0; stride as usize * draws.len()];
        for (slot, &(level, face)) in faces.chunks_mut(stride as usize).zip(&draws) {
            let at = [face as f32, (CLOUD_SIDE >> level) as f32, 0.0, 0.0];
            let bytes = bytemuck::bytes_of(&at);
            slot[..bytes.len()].copy_from_slice(bytes);
        }
        let buffer = self.buffer(&faces, wgpu::BufferUsages::UNIFORM);
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic cube face"),
            layout: &self.face_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(size_of::<[f32; 4]>() as u64),
                }),
            }],
        });
        for (slot, &(level, face)) in draws.iter().enumerate() {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: face,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mosaic cloud bake"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.cloud_bake);
            pass.set_bind_group(0, &group, &[(slot as u64 * stride) as u32]);
            pass.draw(0..3, 0..1);
        }
        let map = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic clouds"),
            layout: &self.cloud_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&map),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(&self.cloud_sampler),
                },
            ],
        })
    }

    fn draw_sprites(&self, pass: &mut wgpu::RenderPass<'_>, first: usize, end: usize) {
        if first >= end {
            return;
        }
        let s = &self.sprites;
        pass.set_pipeline(&s.pipeline);
        pass.set_bind_group(0, &self.frame_group, &[0]);
        pass.set_bind_group(1, &s.group, &[]);
        pass.set_vertex_buffer(0, s.quad.slice(..));
        pass.set_vertex_buffer(
            1,
            s.instances
                .slice(SPRITE * first as u64..SPRITE * end as u64),
        );
        pass.draw(0..6, 0..(end - first) as u32);
    }

    fn buffer(&self, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
    }
}

// Ground and overlays: no test, no writes. Raised faces: the nearer wins, in reversed depth, and is written.
// The raised layers draw first; the ground then draws only where none of them did, so no hidden ground is shaded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Depth {
    Raised,
    Ground,
    Over,
}

pub(crate) fn depth(depth: Depth) -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(depth == Depth::Raised),
        depth_compare: Some(match depth {
            Depth::Raised => wgpu::CompareFunction::Greater,
            Depth::Ground => wgpu::CompareFunction::Equal,
            Depth::Over => wgpu::CompareFunction::Always,
        }),
        stencil: Default::default(),
        bias: Default::default(),
    })
}

fn capsule() -> (Vec<[f32; 3]>, Vec<u16>) {
    let mut vertices = vec![
        [0.0, 0.0, -1.0],
        [1.0, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
    ];
    let mut indices = vec![0, 1, 2, 1, 3, 2];
    let centre = vertices.len() as u16;
    vertices.push([2.0, 0.0, 0.0]);
    for k in 0..=DISC {
        let a = PI * k as f32 / DISC as f32;
        let along = if k == 0 || k == DISC { 0.0 } else { a.sin() };
        vertices.push([2.0, along, a.cos()]);
    }
    for k in 0..DISC as u16 {
        indices.extend([centre, centre + 1 + k, centre + 2 + k]);
    }
    (vertices, indices)
}

pub(crate) type Grid = (Vec<[u16; 2]>, Vec<u32>, Vec<u32>);

pub(crate) fn grid(cols: u16, rows: u16, step: [u16; 2], paint: u32) -> Grid {
    let mut corners = Vec::with_capacity(usize::from(cols + 1) * usize::from(rows + 1));
    for j in 0..=rows {
        for i in 0..=cols {
            corners.push([i * step[0], j * step[1]]);
        }
    }
    let at = |i: u16, j: u16| u32::from(j) * u32::from(cols + 1) + u32::from(i);
    let mut indices = Vec::with_capacity(usize::from(cols) * usize::from(rows) * 6);
    for j in 0..rows {
        for i in 0..cols {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    let classes = vec![paint; corners.len()];
    (corners, classes, indices)
}

fn draw_mesh(pass: &mut wgpu::RenderPass<'_>, mesh: &Mesh) {
    pass.set_vertex_buffer(0, mesh.corners.slice(..));
    pass.set_vertex_buffer(1, mesh.classes.slice(..));
    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..mesh.count, 0, 0..1);
}

// An authored sRGB colour in linear light.
pub(crate) fn linear(rgb: Rgb) -> Rgb {
    rgb.map(|c| match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    })
}

fn picture_texture(device: &wgpu::Device, format: wgpu::TextureFormat, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mosaic pictures"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn sprite_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    atlas: &wgpu::Texture,
    own: &wgpu::Texture,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mosaic sprites"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(
                    &atlas.create_view(&Default::default()),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&own.create_view(&Default::default())),
            },
        ],
    })
}

fn instance_buffer(device: &wgpu::Device, count: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mosaic sprites"),
        size: SPRITE * count,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn draw_buffer(device: &wgpu::Device, stride: u64, slots: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mosaic draws"),
        size: stride * slots,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn frame_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    draws: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mosaic frame"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: draws,
                    offset: 0,
                    size: NonZeroU64::new(size_of::<DrawUniform>() as u64),
                }),
            },
        ],
    })
}
