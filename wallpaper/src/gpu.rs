//! Drawing with the graphics card. Everything ends up in one texture per picture size, which is
//! then shown on each monitor of that size, or read back for a preview.

use crate::canvas::{Canvas, Glyph};
use crate::overlay::{Overlay, atlas};
use crate::painter::{Desktop, Grid};
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::*;

const FORMAT: TextureFormat = TextureFormat::Bgra8Unorm;

pub struct Gpu {

    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    shader: ShaderModule,
    across: ComputePipeline,
    down: ComputePipeline,
    picture: RenderPipeline,
    sampler: Sampler,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shape {
    rows: u32,
    cols: u32,
    cw: u32,
    ch: u32,
    skip: u32,
    height: u32,
    glow: f32,
    vignette: f32,
    fine: f32,
    pad: [u32; 3],
    accent: [f32; 4],
    base: [f32; 4],
    second: [f32; 4],
    lens: [f32; 4],
}

/// Buffers and textures for one picture size.
pub struct Sheet {
    /// No two sheets share a number.
    pub id: u64,
    size: Grid,
    shape: Buffer,
    cells: Buffer,
    extra: Buffer,
    panels: Texture,
    groups: [BindGroup; 6],
    finished: Texture,
}

pub fn instance() -> Instance {
    Instance::new(&InstanceDescriptor { backends: Backends::VULKAN, ..Default::default() })
}

impl Gpu {
    /// `surface`: a window the card must be able to draw on.
    pub fn new(instance: Instance, surface: Option<&Surface<'_>>) -> Result<Self, String> {
        // On a laptop with two cards the small one is plenty for this.
        let options = RequestAdapterOptions { power_preference: PowerPreference::LowPower, compatible_surface: surface, ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| format!("no graphics card with Vulkan: {e}"))?;
        let limits = Limits { max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d, ..Limits::downlevel_defaults() };
        let wanted = DeviceDescriptor { required_limits: limits, memory_hints: MemoryHints::MemoryUsage, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wanted)).map_err(|e| e.to_string())?;
        let shader = device.create_shader_module(include_wgsl!("shader.wgsl"));
        let compute = |entry| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (across, down) = (compute("across"), compute("down"));
        let picture = render_pipeline(&device, &shader, "corner", "picture", FORMAT);
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        Ok(Self { adapter, device, queue, shader, across, down, picture, sampler })
    }

    /// The pipeline that shows a finished picture on a monitor.
    pub fn show_pipeline(&self, format: TextureFormat) -> RenderPipeline {
        render_pipeline(&self.device, &self.shader, "sheet", "show", format)
    }

    pub fn sheet(&self, size: Grid, font: &str) -> Result<Sheet, String> {
        let cells = (size.rows * size.cols) as u64;
        let buffer = |bytes: u64, usage| self.device.create_buffer(&BufferDescriptor { label: None, size: bytes, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let shape = buffer(size_of::<Shape>() as u64, BufferUsages::UNIFORM);
        let cell_buffer = buffer(cells * size_of::<Glyph>() as u64, BufferUsages::STORAGE);
        let extra = buffer(cells * 16, BufferUsages::STORAGE);
        let half_done = buffer(cells * 32, BufferUsages::STORAGE);
        let light = buffer(cells * 16, BufferUsages::STORAGE);
        let texture = |width, height, format, usage| {
            self.device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let read = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let glyphs = texture((128 * size.cw) as u32, size.ch as u32, TextureFormat::R8Unorm, read);
        let masks = atlas(font, size.cw, size.ch).map_err(|e| e.to_string())?;
        self.fill(&glyphs, &masks, 128 * size.cw);
        let panels = texture(size.width, size.height, FORMAT, read);
        let finished = texture(size.width, size.height, FORMAT, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC);

        let view = |t: &Texture| t.create_view(&Default::default());
        let (glyph_view, panel_view) = (view(&glyphs), view(&panels));
        let group = |layout: BindGroupLayout, entries: &[(u32, BindingResource)]| {
            let entries: Vec<_> = entries.iter().map(|(binding, r)| BindGroupEntry { binding: *binding, resource: r.clone() }).collect();
            self.device.create_bind_group(&BindGroupDescriptor { label: None, layout: &layout, entries: &entries })
        };
        let (a, b, c) = ((0, shape.as_entire_binding()), (1, cell_buffer.as_entire_binding()), (2, extra.as_entire_binding()));
        let groups = [
            group(self.across.get_bind_group_layout(0), &[a.clone(), b.clone(), c]),
            group(self.across.get_bind_group_layout(1), &[(0, half_done.as_entire_binding())]),
            group(self.down.get_bind_group_layout(0), std::slice::from_ref(&a)),
            group(self.down.get_bind_group_layout(1), &[(0, half_done.as_entire_binding()), (1, light.as_entire_binding())]),
            group(self.picture.get_bind_group_layout(0), &[a, b]),
            group(
                self.picture.get_bind_group_layout(1),
                &[(2, light.as_entire_binding()), (3, BindingResource::TextureView(&glyph_view)), (4, BindingResource::TextureView(&panel_view))],
            ),
        ];
        static COUNT: AtomicU64 = AtomicU64::new(1);
        Ok(Sheet { id: COUNT.fetch_add(1, Ordering::Relaxed), size, shape, cells: cell_buffer, extra, panels, groups, finished })
    }

    fn fill(&self, texture: &Texture, bytes: &[u8], stride: usize) {
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride as u32), rows_per_image: None };
        self.queue.write_texture(texture.as_image_copy(), bytes, layout, texture.size());
    }

    pub fn set_overlay(&self, sheet: &Sheet, overlay: &Overlay) {
        self.fill(&sheet.panels, &overlay.pixels, overlay.stride);
        self.queue.write_buffer(&sheet.extra, 0, bytemuck::cast_slice(&overlay.light));
    }

    /// Draw the characters into the sheet's picture.
    pub fn draw(&self, sheet: &Sheet, canvas: &Canvas, glow: bool, vignette: bool, colors: Option<Desktop>) {
        let size = sheet.size;
        let shape = Shape {
            rows: size.rows as u32,
            cols: size.cols as u32,
            cw: size.cw as u32,
            ch: size.ch as u32,
            skip: (size.rows * size.ch) as u32 - size.height,
            height: size.height,
            glow: f32::from(glow),
            vignette: f32::from(vignette),
            fine: canvas.fine() as f32,
            pad: [0; 3],
            accent: colors.map_or([0.0; 4], |c| [c.accent[0], c.accent[1], c.accent[2], 1.0]),
            base: colors.map_or([0.0; 4], |c| [c.base[0], c.base[1], c.base[2], 1.0]),
            second: colors.map_or([0.0; 4], |c| [c.second[0], c.second[1], c.second[2], 1.0]),
            // from cells to pixels of the sheet
            lens: {
                let [c, r, wide, strength] = canvas.lens;
                [c * size.cw as f32, r * size.ch as f32 - ((size.rows * size.ch) as u32 - size.height) as f32, wide * size.cw as f32, strength]
            },
        };
        self.queue.write_buffer(&sheet.shape, 0, bytemuck::bytes_of(&shape));
        self.queue.write_buffer(&sheet.cells, 0, bytemuck::cast_slice(&canvas.cells));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            let groups = ((size.rows * size.cols) as u32).div_ceil(64);
            for (pipeline, i) in [(&self.across, 0), (&self.down, 2)] {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &sheet.groups[i], &[]);
                pass.set_bind_group(1, &sheet.groups[i + 1], &[]);
                pass.dispatch_workgroups(groups, 1, 1);
            }
        }
        pass_over(&mut encoder, &sheet.finished.create_view(&Default::default()), &self.picture, &[&sheet.groups[4], &sheet.groups[5]]);
        self.queue.submit([encoder.finish()]);
    }

    /// What `show` needs to put a sheet's picture on a monitor.
    pub fn show_group(&self, sheet: &Sheet, pipeline: &RenderPipeline) -> BindGroup {
        self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&sheet.finished.create_view(&Default::default())) },
                BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    pub fn show(&self, target: &TextureView, pipeline: &RenderPipeline, group: &BindGroup) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        pass_over(&mut encoder, target, pipeline, &[group]);
        self.queue.submit([encoder.finish()]);
    }

    /// The finished picture as BGRA bytes without gaps.
    pub fn read(&self, sheet: &Sheet) -> Result<Vec<u8>, String> {
        let (line, height) = (sheet.size.width * 4, sheet.size.height);
        let stride = line.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: (stride * height) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None };
        encoder.copy_texture_to_buffer(sheet.finished.as_image_copy(), TexelCopyBufferInfo { buffer: &buffer, layout }, sheet.finished.size());
        self.queue.submit([encoder.finish()]);
        buffer.map_async(MapMode::Read, .., |_| {});
        self.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let data = buffer.slice(..).get_mapped_range();
        Ok(data.chunks(stride as usize).flat_map(|row| &row[..line as usize]).copied().collect())
    }
}

fn pass_over(encoder: &mut CommandEncoder, target: &TextureView, pipeline: &RenderPipeline, groups: &[&BindGroup]) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    for (i, group) in groups.iter().enumerate() {
        pass.set_bind_group(i as u32, *group, &[]);
    }
    pass.draw(0..3, 0..1);
}

fn render_pipeline(device: &Device, shader: &ShaderModule, vertex: &str, fragment: &str, format: TextureFormat) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: None,
        vertex: VertexState { module: shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState { module: shader, entry_point: Some(fragment), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        multiview_mask: None,
        cache: None,
    })
}
