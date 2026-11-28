use std::f32::consts::PI;
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex, PoisonError};

use bytemuck::{Pod, Zeroable};
use tessera::LinePoint;
use wgpu::util::DeviceExt;

use crate::style::Rgb;
use crate::text::Text;

pub(crate) const SAMPLES: u32 = 4;
pub(crate) const CLASSES: usize = tessera::MAX_CLASSES;
const DISC: u32 = 8;
const TEMPLATE_LEN: u32 = 6 + 2 * DISC * 3;
const POINT: u64 = size_of::<LinePoint>() as u64;
const ERRORS: usize = 16;
const SPRITE: u64 = size_of::<Sprite>() as u64;
pub(crate) const OWN_SIDE: u32 = 2048;

pub(crate) type Palette = [[f32; 4]; CLASSES];
pub(crate) type Paints = [[[f32; 4]; 3]; CLASSES];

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
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct DrawUniform {
    pub origin: [u32; 4],
    pub cap: [f32; 4],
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
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    pub level: i16,
    first: u32,
    count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pipe {
    Cap,
    Tile,
    Edge,
    Line,
}

pub(crate) enum Geometry<'a> {
    Mesh(&'a Mesh),
    Run(&'a Lines, Run),
}

pub(crate) struct DrawCall<'a> {
    pub pipe: Pipe,
    pub paint: &'a wgpu::BindGroup,
    pub geometry: Geometry<'a>,
    pub uniform: DrawUniform,
}

pub(crate) struct Table {
    buffer: wgpu::Buffer,
    pub group: wgpu::BindGroup,
}

pub(crate) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    tile: wgpu::RenderPipeline,
    cap: wgpu::RenderPipeline,
    edge: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    template: wgpu::Buffer,
    globals: wgpu::Buffer,
    draws: wgpu::Buffer,
    stride: u64,
    frame_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    palette_layout: wgpu::BindGroupLayout,
    paints_layout: wgpu::BindGroupLayout,
    multisampled: Option<([u32; 2], wgpu::TextureView)>,
    uniforms: Vec<u8>,
    errors: Arc<Mutex<Vec<String>>>,
    sprites: Sprites,
}

struct Sprites {
    pipeline: wgpu::RenderPipeline,
    quad: wgpu::Buffer,
    instances: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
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
        let uniform = |binding: u32, size: usize, dynamic: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: NonZeroU64::new(size as u64),
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic frame"),
            entries: &[
                uniform(0, size_of::<Globals>(), false),
                uniform(1, size_of::<DrawUniform>(), true),
            ],
        });
        let palette_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic palette"),
            entries: &[uniform(0, size_of::<Palette>(), false)],
        });
        let paints_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic paints"),
            entries: &[uniform(1, size_of::<Paints>(), false)],
        });
        let layout = |paint: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("mosaic"),
                bind_group_layouts: &[Some(&frame_layout), Some(paint)],
                immediate_size: 0,
            })
        };
        let (shapes, strokes) = (layout(&palette_layout), layout(&paints_layout));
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
        ];
        let pipeline = |entry: &str, stroke: bool| {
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
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    alpha_to_coverage_enabled: stroke,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: stroke.then_some(wgpu::BlendState {
                            color: wgpu::BlendComponent::REPLACE,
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
        let picture = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sprite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic sprites"),
            entries: &[
                picture(2),
                picture(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite"),
            layout: Some(&layout(&sprite_layout)),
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
                        ],
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mosaic nearest"),
            ..Default::default()
        });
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
            group: sprite_group(device, &sprite_layout, &atlas, &own, &sampler),
            layout: sprite_layout,
            sampler,
            format: sprite_format,
            atlas,
            own,
        };
        let template = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mosaic capsule"),
            contents: bytemuck::cast_slice(&capsule()),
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
            tile: pipeline("tile", false),
            cap: pipeline("cap", false),
            edge: pipeline("edge", true),
            line: pipeline("line", true),
            template,
            globals,
            draws,
            stride,
            frame_layout,
            frame_group,
            palette_layout,
            paints_layout,
            multisampled: None,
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
        s.group = sprite_group(&self.device, &s.layout, &s.atlas, &s.own, &s.sampler);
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

    // `points` sorted by level, as a tile holds them.
    pub(crate) fn lines(&self, points: &[LinePoint]) -> Lines {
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
        Lines {
            points: self.buffer(bytemuck::cast_slice(points), wgpu::BufferUsages::VERTEX),
            runs,
        }
    }

    pub(crate) fn table(&self, lines: bool) -> Table {
        let (size, layout, binding) = match lines {
            false => (size_of::<Palette>(), &self.palette_layout, 0),
            true => (size_of::<Paints>(), &self.paints_layout, 1),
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

    pub(crate) fn write(&self, table: &Table, rows: &[[f32; 4]]) {
        self.queue
            .write_buffer(&table.buffer, 0, bytemuck::cast_slice(rows));
    }

    // An authored colour as the target format stores it.
    pub(crate) fn colour(&self, rgb: Rgb) -> [f32; 4] {
        let channel = |c: f32| match self.format.is_srgb() {
            false => c,
            true if c <= 0.04045 => c / 12.92,
            true => ((c + 0.055) / 1.055).powf(2.4),
        };
        [channel(rgb[0]), channel(rgb[1]), channel(rgb[2]), 1.0]
    }

    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        clear: [f32; 4],
        globals: &Globals,
        calls: &[DrawCall],
        overlay: Overlay,
    ) {
        let sprites = overlay.sprites;
        if self.multisampled.as_ref().is_none_or(|(s, _)| *s != size) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("mosaic multisampled"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.multisampled = Some((size, texture.create_view(&Default::default())));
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
        {
            let (_, view) = self.multisampled.as_ref().expect("made above");
            let [r, g, b, a] = clear.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mosaic"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pipe = None;
            for (i, call) in calls.iter().enumerate() {
                if pipe != Some(call.pipe) {
                    pipe = Some(call.pipe);
                    pass.set_pipeline(match call.pipe {
                        Pipe::Cap => &self.cap,
                        Pipe::Tile => &self.tile,
                        Pipe::Edge => &self.edge,
                        Pipe::Line => &self.line,
                    });
                }
                pass.set_bind_group(0, &self.frame_group, &[(i as u64 * self.stride) as u32]);
                pass.set_bind_group(1, call.paint, &[]);
                match call.geometry {
                    Geometry::Mesh(mesh) => {
                        pass.set_vertex_buffer(0, mesh.corners.slice(..));
                        pass.set_vertex_buffer(1, mesh.classes.slice(..));
                        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..mesh.count, 0, 0..1);
                    }
                    Geometry::Run(lines, run) => {
                        let (first, last) =
                            (u64::from(run.first), u64::from(run.first + run.count));
                        pass.set_vertex_buffer(0, self.template.slice(..));
                        pass.set_vertex_buffer(
                            1,
                            lines.points.slice(first * POINT..(last - 1) * POINT),
                        );
                        pass.set_vertex_buffer(
                            2,
                            lines.points.slice((first + 1) * POINT..last * POINT),
                        );
                        pass.draw(0..TEMPLATE_LEN, 0..run.count - 1);
                    }
                }
            }
            let icons = overlay.icons.min(sprites.len());
            self.draw_sprites(&mut pass, 0, icons);
            if let Some(text) = overlay.text {
                text.draw(&mut pass, &self.frame_group);
            }
            self.draw_sprites(&mut pass, icons, sprites.len());
        }
        self.queue.submit([encoder.finish()]);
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

// Per vertex: which end (0 at the first point, 1 at the next), then the offset along and across the segment in half widths.
fn capsule() -> Vec<[f32; 3]> {
    let mut out = vec![
        [0.0, 0.0, -1.0],
        [1.0, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, -1.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ];
    for (end, sign) in [(0.0, -1.0), (1.0, 1.0)] {
        let rim = |k: u32| {
            let a = PI * k as f32 / DISC as f32;
            let along = if k == 0 || k == DISC { 0.0 } else { a.sin() };
            [end, sign * along, a.cos()]
        };
        for k in 0..DISC {
            out.extend([[end, 0.0, 0.0], rim(k), rim(k + 1)]);
        }
    }
    out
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
    sampler: &wgpu::Sampler,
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
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sampler),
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
