use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::style::Rgb;

pub(crate) const SAMPLES: u32 = 4;
pub(crate) const PALETTE_LEN: usize = tessera::MAX_CLASSES;

pub(crate) type Palette = [[f32; 4]; PALETTE_LEN];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Globals {
    pub centre: [u32; 4],
    pub frame: [f32; 4],
    pub screen: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct DrawUniform {
    pub origin: [u32; 4],
    pub cap: [f32; 4],
}

pub(crate) struct Mesh {
    corners: wgpu::Buffer,
    classes: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Cap,
    Tile,
}

pub(crate) struct DrawCall<'a> {
    pub shape: Shape,
    pub paint: &'a wgpu::BindGroup,
    pub mesh: &'a Mesh,
    pub uniform: DrawUniform,
}

pub(crate) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    tile: wgpu::RenderPipeline,
    cap: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    draws: wgpu::Buffer,
    stride: u64,
    frame_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    paint_layout: wgpu::BindGroupLayout,
    multisampled: Option<([u32; 2], wgpu::TextureView)>,
    uniforms: Vec<u8>,
}

impl Gpu {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Gpu {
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
        let paint_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mosaic paint"),
            entries: &[uniform(0, size_of::<Palette>(), false)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mosaic"),
            bind_group_layouts: &[Some(&frame_layout), Some(&paint_layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mosaic"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers: &[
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
                    ],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fill"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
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
            tile: pipeline("tile"),
            cap: pipeline("cap"),
            globals,
            draws,
            stride,
            frame_layout,
            frame_group,
            paint_layout,
            multisampled: None,
            uniforms: Vec::new(),
        }
    }

    pub(crate) fn mesh(&self, corners: &[[u16; 2]], classes: &[u32], indices: &[u32]) -> Mesh {
        let buffer = |contents: &[u8], usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents,
                    usage,
                })
        };
        Mesh {
            corners: buffer(bytemuck::cast_slice(corners), wgpu::BufferUsages::VERTEX),
            classes: buffer(bytemuck::cast_slice(classes), wgpu::BufferUsages::VERTEX),
            indices: buffer(bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX),
            count: indices.len() as u32,
        }
    }

    pub(crate) fn paint(&self, colours: &[Option<Rgb>]) -> wgpu::BindGroup {
        let mut palette: Palette = [[0.0; 4]; PALETTE_LEN];
        for (slot, &c) in palette.iter_mut().zip(colours) {
            *slot = self.colour(c);
        }
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mosaic palette"),
                contents: bytemuck::cast_slice(&palette),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mosaic palette"),
            layout: &self.paint_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    pub(crate) fn colour(&self, rgb: Option<Rgb>) -> [f32; 4] {
        let Some(rgb) = rgb else {
            return [0.0; 4];
        };
        let channel = |c: u8| {
            let c = f32::from(c) / 255.0;
            match self.format.is_srgb() {
                false => c,
                true if c <= 0.04045 => c / 12.92,
                true => ((c + 0.055) / 1.055).powf(2.4),
            }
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
    ) {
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
            let mut shape = None;
            for (i, call) in calls.iter().enumerate() {
                if shape != Some(call.shape) {
                    shape = Some(call.shape);
                    pass.set_pipeline(match call.shape {
                        Shape::Cap => &self.cap,
                        Shape::Tile => &self.tile,
                    });
                }
                pass.set_bind_group(0, &self.frame_group, &[(i as u64 * self.stride) as u32]);
                pass.set_bind_group(1, call.paint, &[]);
                pass.set_vertex_buffer(0, call.mesh.corners.slice(..));
                pass.set_vertex_buffer(1, call.mesh.classes.slice(..));
                pass.set_index_buffer(call.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..call.mesh.count, 0, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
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
