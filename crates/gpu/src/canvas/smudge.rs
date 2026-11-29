//! Smudge and wet-paint passes work over bounded regions. Wet paint laid apart can keep color and
//! coverage in storage textures across passes and synthesize directly into its layer. Other strokes
//! use window buffers with only the pixels a batch reads or writes, copied in and out. Both paths
//! snapshot the layer a tile at a time, as the stroke first writes there. A stroke painting into a
//! layer's store (`store.rs`) also keeps the layer and height as they were.

use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::num::NonZeroU64;

use procraft_engine::document::LayerId;
use procraft_engine::geom::{IRect, Vec2};

use super::{
    Canvas, Kept, LAYER_FORMAT, SLOT, SMUDGE_UNIFORM_SIZE, Smudge, SmudgeUniform, StampInstance, UniformData, copy_at,
    extent, smudge_params, texture,
};
use crate::Gpu;

/// The side of the tiles a smudge stroke of a big brush keeps (pixels). Each window copies each
/// tile it covers in and out, a copy at a time, and on OpenGL each copy costs the CPU a good deal:
/// with tiles half as wide, a big wet brush's frame took three times the copies (and a third more
/// time).
pub(super) const TILE: u32 = 512;
/// The side of a thin brush's tiles (see [`tile_for`]): in a big brush's tiles a thin stroke held
/// two to three times the memory (its tiles, and its marks' copies of them, see `rewind.rs`).
pub(super) const THIN_TILE: u32 = 256;
/// The widest brush (canvas pixels across) whose strokes keep thin tiles: a wider one's stroke, in
/// tiles half as wide, took longer to lay again as it ended (its tiles gone back over and put
/// together a copy at a time), a medium brush's half as long again on OpenGL.
const THIN_MOST: f32 = 32.0;
const PREVIEW_TILE: i32 = 64;

/// Where a copy from a texture may put its rows in a window's buffer: at a multiple of this many
/// bytes. Direct3D 12 without unrestricted copy pitches (on Windows 10, and with older drivers, as
/// many integrated GPUs have) places them only so (see `crate::placed`): a tile copied into a
/// window wider than it anywhere else wrote over its neighbours in the window with whatever
/// wgpu's buffer for the copy held (blocks of the layer gone, stale or doubled as the stroke went
/// on).
const PLACEMENT: u32 = crate::placed::PLACEMENT as u32;
const _: () = assert!(TILE.is_multiple_of(PLACEMENT / 4), "tiles start on a column copies can start at");
const _: () = assert!(THIN_TILE.is_multiple_of(PLACEMENT / 4), "tiles start on a column copies can start at");

/// The side of the tiles a stroke keeps, of a brush `diameter` canvas pixels across (none told: a
/// big brush's), on OpenGL (`gl`) a big brush's whatever the brush: each copy costs the CPU there.
pub(super) fn tile_for(diameter: Option<f32>, gl: bool) -> u32 {
    match diameter {
        Some(d) if d <= THIN_MOST && !gl => THIN_TILE,
        _ => TILE,
    }
}

/// The most bytes a window takes for work laid together in it: past it, the work goes in windows of
/// its own (only a piece that reaches further than this by itself takes one bigger).
const TOGETHER_MOST: u64 = 4 << 20;

/// All of a dispatch's cells or texels (see `part` in the shader).
pub(super) const WHOLE: u32 = 0xffff_0000;

/// The part of a dispatch's cells or texels from (x0, y0) up to (x1, y1), as the shader takes it.
fn part(x0: u32, y0: u32, x1: u32, y1: u32) -> u32 {
    x0.min(255) | (y0.min(255) << 8) | (x1.min(255) << 16) | (y1.min(255) << 24)
}

/// What a smudge stroke keeps besides the layer as it was: the colour its stamps mixed (wet paint
/// laid apart, at full strength: with the layer as it was and how much of the paint shows, the
/// stroke as laid), how much each pixel has taken (the modulated mode) and how much of the paint
/// shows (laid apart, the amount's second half).
#[derive(Clone, Copy)]
pub(super) struct Keeps {
    pub grained: bool,
    pub amount: bool,
    pub shown: bool,
}

impl Keeps {
    /// The halves the amount buffer has (each as big as the work buffer), at least one.
    fn halves(self) -> u64 {
        if self.shown { 2 } else { 1 }
    }
}

/// What a smudge stroke keeps of a tile of its layer once it has written there: the layer as it
/// was, and (as it keeps them) the colour the stroke mixed, how much each pixel has taken and how much of
/// the paint shows (these two f32s a pixel, as their bytes); and the textures it changes besides
/// the one it works in as they were (see [`Canvas::smudge_also`]).
pub(super) struct Tile {
    /// The tile's first pixel in its backing textures. Resident tiles share a texture region.
    pub(super) origin: [i32; 2],
    pub(super) before: wgpu::Texture,
    pub(super) grained: Option<wgpu::Texture>,
    pub(super) amount: Option<wgpu::Texture>,
    pub(super) shown: Option<wgpu::Texture>,
    pub(super) more: Vec<wgpu::Texture>,
}

impl Tile {
    pub(super) fn independent(&self, side: u32) -> bool {
        self.origin == [0, 0] && self.before.width() <= side && self.before.height() <= side
    }
}

/// What of a tile a kind of what the stroke keeps is in (none where the stroke doesn't keep it).
type KeptOf = fn(&Tile) -> Option<&wgpu::Texture>;

/// The buffers a smudge stroke's passes work in (see the module): the layer as the stroke has left
/// it, the colour the stroke mixed, the amounts (both halves), and the layer as it was (which wet
/// paint laid apart reads the stroke as laid from).
pub(super) struct Window {
    work: wgpu::Buffer,
    grained: Option<wgpu::Buffer>,
    amount: Option<wgpu::Buffer>,
    before: wgpu::Texture,
    before_view: wgpu::TextureView,
    /// Bytes the work buffer holds (each of the amount's halves as many).
    bytes: u64,
}

pub(super) struct WetPipelines {
    layout: wgpu::BindGroupLayout,
    deposit: wgpu::ComputePipeline,
    deposit_run: wgpu::ComputePipeline,
    synthesize: wgpu::ComputePipeline,
    plots: wgpu::ComputePipeline,
    pickup: wgpu::ComputePipeline,
    tiled: Option<TiledPaint>,
    half: Option<HalfPipelines>,
}

struct HalfPipelines {
    copy: wgpu::ComputePipeline,
    copy_layout: wgpu::BindGroupLayout,
    expand: wgpu::ComputePipeline,
    expand_layout: wgpu::BindGroupLayout,
}

impl HalfPipelines {
    fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Option<Self> {
        let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("half resolution wet tip"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/wet_preview.wgsl").into()),
        });
        let entries: [_; 9] = std::array::from_fn(|i| {
            let binding = i as u32;
            wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: match binding {
                    0 => wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(size_of::<HalfPatch>() as u64),
                    },
                    1..=4 => wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    _ => wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                },
                count: None,
            }
        });
        let make = |entry, entries: &[wgpu::BindGroupLayoutEntry]| {
            let layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(entry), entries });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache,
            });
            (pipeline, layout)
        };
        let (copy, copy_layout) = make("copy_half", &entries);
        let [uniform, before, grained, _, _, dest, ..] = entries;
        let (expand, expand_layout) = make("expand_half", &[uniform, before, grained, dest]);
        let half = Self { copy, copy_layout, expand, expand_layout };
        if let Some(error) = pollster::block_on(invalid.pop()) {
            log::warn!("half resolution wet tip is unavailable: {error}");
            return None;
        }
        Some(half)
    }
}

struct TiledPaint {
    layout: wgpu::BindGroupLayout,
    deposit: wgpu::ComputePipeline,
    pickup: wgpu::ComputePipeline,
    carries: wgpu::ComputePipeline,
    plots: wgpu::ComputePipeline,
}

struct PlotBuffers {
    stamps: wgpu::Buffer,
    tiles: wgpu::Buffer,
    bind: wgpu::BindGroup,
    render: u64,
}

impl PlotBuffers {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sizes: [u64; 2], render: u64) -> Self {
        let limit = device.limits().max_storage_buffer_binding_size;
        let [stamps, tiles] = sizes.map(|bytes| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wet stroke plots"),
                size: bytes.next_power_of_two().min(limit),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wet stroke plots"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: stamps.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: tiles.as_entire_binding() },
            ],
        });
        Self { stamps, tiles, bind, render }
    }
}

impl WetPipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        brush_layout: &wgpu::BindGroupLayout,
        window_entries: &[wgpu::BindGroupLayoutEntry],
        cache: Option<&wgpu::PipelineCache>,
    ) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
            || device.limits().max_storage_textures_per_shader_stage < 4
        {
            return None;
        }
        let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut entries: Vec<_> = window_entries.iter().copied().filter(|e| !matches!(e.binding, 1 | 3 | 4)).collect();
        for (binding, access) in [
            (1, wgpu::StorageTextureAccess::WriteOnly),
            (3, wgpu::StorageTextureAccess::ReadWrite),
            (4, wgpu::StorageTextureAccess::ReadWrite),
            (10, wgpu::StorageTextureAccess::ReadWrite),
        ] {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access,
                    format: LAYER_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            });
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("resident wet paint"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("resident wet paint"),
            bind_group_layouts: &[Some(&layout), Some(brush_layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("resident wet paint"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../shaders/blend.wgsl"),
                    include_str!("../shaders/smudge.wgsl"),
                    include_str!("../shaders/smudge_resident.wgsl"),
                    include_str!("../shaders/smudge_compute.wgsl")
                )
                .into(),
            ),
        });
        let pass = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("resident wet paint"),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache,
            })
        };
        let deposit = pass("cs_deposit");
        let deposit_run = pass("cs_deposit_run");
        let synthesize = pass("cs_synthesize");
        let plots = pass("cs_wet_plots");
        let pickup = pass("cs_wet_pickup");
        if let Some(error) = pollster::block_on(invalid.pop()) {
            log::warn!("resident wet paint is unavailable: {error}");
            return None;
        }
        let tiled = (device.limits().max_bind_groups >= 3 && device.limits().max_storage_buffers_per_shader_stage >= 3)
            .then(|| {
                let entries = [0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                });
                let bins = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("stamp tiles"),
                    entries: &entries,
                });
                let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("stamp tiles"),
                    bind_group_layouts: &[Some(&layout), Some(brush_layout), Some(&bins)],
                    immediate_size: 0,
                });
                let make = |name| {
                    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                        label: Some(name),
                        layout: Some(&pipeline_layout),
                        module: &module,
                        entry_point: Some(name),
                        compilation_options: Default::default(),
                        cache,
                    })
                };
                TiledPaint {
                    layout: bins,
                    deposit: make("cs_paint_tiles"),
                    pickup: make("cs_atlas_pickup"),
                    carries: make("cs_atlas_carries"),
                    plots: make("cs_atlas_plots"),
                }
            });
        let half = HalfPipelines::new(device, cache);
        Some(Self { layout, deposit, deposit_run, synthesize, plots, pickup, tiled, half })
    }
}

/// Paint and coverage shared by the whole stroke. Only tiles the stroke touches are initialized.
pub(super) struct WetTextures {
    bounds: IRect,
    step: u32,
    before: wgpu::TextureView,
    grained: wgpu::TextureView,
    amount: wgpu::TextureView,
    shown: wgpu::TextureView,
    zero: wgpu::Texture,
    has_amount: bool,
    bind: Option<WetBind>,
}

struct WetBind {
    buffers: [wgpu::Buffer; 3],
    views: [wgpu::TextureView; 5],
    group: wgpu::BindGroup,
}

impl WetTextures {
    fn bytes(size: IRect, has_amount: bool) -> u64 {
        u64::from(size.width()) * u64::from(size.height()) * if has_amount { 16 } else { 12 }
    }

    fn fits(size: IRect, has_amount: bool, low_memory: bool) -> bool {
        let limit = if low_memory { 32 << 20 } else { 64 << 20 };
        Self::bytes(size, has_amount) <= limit
    }

    fn new(gpu: &Gpu, size: IRect, side: u32, has_amount: bool) -> Option<Self> {
        Self::with_step(gpu, size, side, has_amount, 1)
    }

    fn with_step(gpu: &Gpu, size: IRect, side: u32, has_amount: bool, step: u32) -> Option<Self> {
        let memory = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let invalid = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let make = |label, width, height| {
            gpu.texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(width, height),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LAYER_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let (w, h) = (size.width().div_ceil(step), size.height().div_ceil(step));
        let before = make("wet paint before", w, h);
        let grained = make("wet paint color", w, h);
        let amount = if has_amount { make("wet paint amount", w, h) } else { make("unused wet amount", 1, 1) };
        let shown = make("wet paint coverage", w, h);
        let zero = texture(gpu, "wet paint zero tile", side, side, LAYER_FORMAT);
        let invalid = pollster::block_on(invalid.pop());
        let memory = pollster::block_on(memory.pop());
        if let Some(error) = invalid.or(memory) {
            log::warn!("using windowed wet paint: {error}");
            return None;
        }
        Some(Self { bounds: size, step, before, grained, amount, shown, zero, has_amount, bind: None })
    }

    fn tile(&self, rect: IRect) -> Tile {
        Tile {
            origin: self.origin_of(rect),
            before: self.before.texture().clone(),
            grained: Some(self.grained.texture().clone()),
            amount: self.has_amount.then(|| self.amount.texture().clone()),
            shown: Some(self.shown.texture().clone()),
            more: Vec::new(),
        }
    }

    fn origin_of(&self, rect: IRect) -> [i32; 2] {
        [rect.x0 - self.bounds.x0, rect.y0 - self.bounds.y0]
    }

    fn copy_into(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, next: &Self, rect: IRect) {
        let [fx, fy] = self.origin_of(rect);
        let [tx, ty] = next.origin_of(rect);
        let size = extent(rect.width(), rect.height());
        let planes = [(&self.before, &next.before), (&self.grained, &next.grained), (&self.shown, &next.shown)];
        for (from, into) in planes.into_iter().chain(self.has_amount.then_some((&self.amount, &next.amount))) {
            gpu.copy_texture_to_texture(
                encoder,
                copy_at(from.texture(), fx, fy),
                copy_at(into.texture(), tx, ty),
                size,
            );
        }
    }

    fn copy_tile_from(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, tile: &Tile, bounds: IRect, rect: IRect) {
        let fx = tile.origin[0] + rect.x0 - bounds.x0;
        let fy = tile.origin[1] + rect.y0 - bounds.y0;
        let [tx, ty] = self.origin_of(rect);
        let size = extent(rect.width(), rect.height());
        let planes = [
            (Some(&tile.before), &self.before),
            (tile.grained.as_ref(), &self.grained),
            (tile.shown.as_ref(), &self.shown),
        ];
        for (from, into) in planes.into_iter().chain(self.has_amount.then_some((tile.amount.as_ref(), &self.amount))) {
            if let Some(from) = from {
                gpu.copy_texture_to_texture(encoder, copy_at(from, fx, fy), copy_at(into.texture(), tx, ty), size);
            }
        }
    }

    pub(super) fn clear_tile(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, rect: IRect) {
        let [x, y] = self.origin_of(rect);
        for into in std::iter::once(&self.shown).chain(self.has_amount.then_some(&self.amount)) {
            gpu.copy_texture_to_texture(
                encoder,
                copy_at(&self.zero, 0, 0),
                copy_at(into.texture(), x, y),
                extent(rect.width(), rect.height()),
            );
        }
    }

    pub(super) fn clear(&self, encoder: &mut wgpu::CommandEncoder) {
        for view in std::iter::once(&self.shown).chain(self.has_amount.then_some(&self.amount)) {
            drop(super::render_pass(
                encoder,
                "reset wet paint coverage",
                view,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            ));
        }
    }

    fn textures(&self) -> impl Iterator<Item = &wgpu::Texture> {
        [&self.before, &self.grained, &self.amount, &self.shown]
            .into_iter()
            .map(wgpu::TextureView::texture)
            .chain(std::iter::once(&self.zero))
    }
}

pub(super) struct WetTip {
    pub after_start: usize,
    layer: LayerId,
    style: super::StrokeStyle,
    reach: IRect,
    footprint: PlotRows,
    damage: PlotRows,
    mask: IRect,
    mask_plot: Option<MaskPlot>,
    paint_prefix: usize,
    plots: usize,
    largest: f32,
    keep_paint_plot: bool,
    second: bool,
}

impl WetTip {
    fn step(&self) -> u32 {
        if !self.style.preview
            && !self.style.from_image
            && (self.style.wet_pull.is_some() || self.second)
            && self.plots >= 1024
            && u64::from(self.reach.width()) * u64::from(self.reach.height()) >= 512 * 512
        {
            2
        } else {
            1
        }
    }

    pub(super) fn pair_start(ops: &[super::Op]) -> Option<usize> {
        use super::Op;
        let start = ops.len().checked_sub(4)?;
        let (before, tip) = ops.split_at_checked(start)?;
        match tip {
            [
                Op::SaveSecondTip(_),
                Op::Stamps { tip: true, second: true, clear: false, carry: false, times: mask, .. },
                Op::SaveInPlaceTip { style, on: true, .. },
                Op::Stamps { tip: true, second: false, clear: false, carry: false, times: paint, .. },
            ] if style.paints_in_place()
                && style.store == 0
                && mask.iter().chain(paint).all(|t| t.copy == 0)
                && !before.iter().any(|op| matches!(op, Op::Stamps { tip: true, .. })) =>
            {
                Some(start)
            }
            _ => None,
        }
    }

    pub(super) fn fits(&self, canvas: &Canvas) -> bool {
        let step = canvas.wet_tip_step(self);
        let reach = preview_reach(self.reach, canvas.full());
        let carry = super::rewind::CARRIED_BYTES + super::WET_PLOTS_TEXELS * 16;
        !reach.is_empty()
            && WetTextures::fits(sampled_size(reach, step), true, canvas.low_memory())
            && canvas.wet_preview_fits(reach, step, carry)
    }

    pub(super) fn at_end(ops: &[super::Op], full: IRect, previous: Option<&WetPreview>) -> Option<Self> {
        use super::Op;
        let (mark, &Op::SaveInPlaceTip { writes, layer, style, on: true }) =
            ops.iter().enumerate().rfind(|(_, op)| matches!(op, Op::SaveInPlaceTip { .. }))?
        else {
            return None;
        };
        if !style.paints_in_place() || style.store != 0 {
            return None;
        }
        let primary = ops.get(mark + 1..)?;
        let mut start = mark;
        while matches!(ops.get(start.wrapping_sub(1)), Some(Op::Stamps { second: true, tip: true, .. })) {
            start -= 1;
        }
        let secondary = ops.get(start..mark)?;
        let second = !secondary.is_empty();
        if second {
            start = start.checked_sub(1)?;
            if !matches!(ops.get(start), Some(Op::SaveSecondTip(_))) {
                return None;
            }
        }
        let mut reach = writes;
        let mut footprint = PlotRows::default();
        let mut damage = PlotRows::default();
        let mut mask = IRect::EMPTY;
        let mut plots = 0;
        let mut largest = 0.0f32;
        for (ops, second) in [(primary, false), (secondary, true)] {
            for op in ops {
                let Op::Stamps { instances, times, second: part, clear: false, tip: true, carry: false, .. } = op
                else {
                    return None;
                };
                if *part != second || times.iter().any(|t| t.copy != 0) {
                    return None;
                }
                if !second {
                    plots += instances.len();
                }
                for stamp in instances {
                    let write = if second {
                        super::quad_reach(stamp).intersect(full)
                    } else {
                        super::in_place_writes(std::slice::from_ref(stamp), full)
                    };
                    footprint.include(write);
                    damage.include(tip_halo(write, full));
                    let rect = if second {
                        mask = mask.union(write);
                        write
                    } else if style.wet_pull.is_some() {
                        largest = largest.max(stamp.radius);
                        plot_reach(stamp, 1, None, full)
                    } else {
                        continue;
                    };
                    let rect = rect.intersect(full);
                    if !second {
                        footprint.include(rect);
                    }
                    reach = reach.union(rect);
                }
            }
        }
        let mask_plot = match secondary {
            [Op::Stamps { instances, style, .. }] => Some(MaskPlot::new(instances, *style, full)),
            _ => None,
        };
        let paint_prefix = previous.and_then(|p| p.paint_plot.as_ref()).map_or(0, |p| p.prefix(primary));
        let keep_paint_plot = primary.len() == 1 && style.wet_pull.is_some() && !style.from_image;
        Some(Self {
            after_start: ops.len() - start - 1,
            layer,
            style,
            reach,
            footprint,
            damage,
            mask,
            mask_plot,
            paint_prefix,
            plots,
            largest,
            keep_paint_plot,
            second,
        })
    }
}

fn sampled_size(rect: IRect, step: u32) -> IRect {
    IRect::from_size(rect.width().div_ceil(step), rect.height().div_ceil(step))
}

fn preview_floor(v: i32) -> i32 {
    v.div_euclid(PREVIEW_TILE) * PREVIEW_TILE
}

fn preview_ceil(v: i32) -> i32 {
    preview_floor(v.saturating_add(PREVIEW_TILE - 1))
}

fn preview_reach(rect: IRect, full: IRect) -> IRect {
    let r = window_reach(rect);
    IRect::new(preview_floor(r.x0), preview_floor(r.y0), preview_ceil(r.x1), preview_ceil(r.y1)).intersect(full)
}

fn sampled_rect(rect: IRect, step: u32) -> IRect {
    let ceil = |v: i32| (v + step as i32 - 1).div_euclid(step as i32);
    IRect::new(ceil(rect.x0), ceil(rect.y0), ceil(rect.x1), ceil(rect.y1))
}

fn tip_halo(rect: IRect, full: IRect) -> IRect {
    if rect.is_empty() {
        return rect;
    }
    IRect::new(rect.x0 - 2, rect.y0 - 2, rect.x1 + 2, rect.y1 + 2).intersect(full)
}

#[derive(Default)]
struct PlotRows {
    spans: Vec<Vec<IRect>>,
}

impl PlotRows {
    fn include(&mut self, rect: IRect) {
        if rect.is_empty() {
            return;
        }
        let first = (rect.y0 / PREVIEW_TILE) as usize;
        let end = ((rect.y1 - 1) / PREVIEW_TILE + 1) as usize;
        if self.spans.len() < end {
            self.spans.resize_with(end, Vec::new);
        }
        let x0 = rect.x0 / PREVIEW_TILE * PREVIEW_TILE;
        let x1 = (rect.x1 - 1) / PREVIEW_TILE * PREVIEW_TILE + PREVIEW_TILE;
        for (row, spans) in self.spans.iter_mut().enumerate().take(end).skip(first) {
            let y = row as i32 * PREVIEW_TILE;
            let rect = IRect::new(x0, y, x1, y + PREVIEW_TILE);
            if let [span] = spans.as_mut_slice()
                && span.x1 >= x0
                && span.x0 <= x1
            {
                *span = span.union(rect);
                continue;
            }
            let from = spans.partition_point(|span| span.x1 < x0);
            let to = spans.partition_point(|span| span.x0 <= x1);
            if from == to {
                spans.insert(from, rect);
            } else if let Some(&last) = spans.get(to - 1)
                && let Some(first) = spans.get_mut(from)
            {
                *first = rect.union(*first).union(last);
                spans.drain(from + 1..to);
            }
        }
    }

    fn in_rect(&self, rect: IRect) -> Vec<IRect> {
        let mut runs: Vec<IRect> = Vec::new();
        let mut prev = 0..0;
        for spans in &self.spans {
            let row = || spans.iter().map(|r| r.intersect(rect)).filter(|r| !r.is_empty());
            let together = row().count() == prev.len()
                && row()
                    .zip(runs.iter().skip(prev.start).take(prev.len()))
                    .all(|(a, b)| a.x0 == b.x0 && a.x1 == b.x1 && a.y0 == b.y1);
            if together {
                for (span, last) in row().zip(runs.iter_mut().skip(prev.start).take(prev.len())) {
                    last.y1 = span.y1;
                }
                continue;
            }
            let start = runs.len();
            runs.extend(row());
            prev = start..runs.len();
        }
        runs
    }

    fn updates(&self, reach: IRect, prepared: IRect) -> Vec<IRect> {
        let kept = reach.intersect(prepared);
        if kept.is_empty() {
            return vec![reach];
        }
        let mut updates = super::filter_layers::around(reach, kept);
        updates.extend(self.in_rect(kept));
        updates
    }

    fn overlaps(&self, rect: IRect) -> bool {
        let first = (rect.y0 / PREVIEW_TILE) as usize;
        let end = ((rect.y1 - 1) / PREVIEW_TILE + 1) as usize;
        self.spans
            .get(first..end.min(self.spans.len()))
            .is_some_and(|rows| rows.iter().flatten().any(|span| !span.intersect(rect).is_empty()))
    }
}

#[derive(PartialEq)]
struct BrushViews {
    brush: wgpu::BindGroup,
    full_shape: Option<wgpu::TextureView>,
    full_grain: Option<wgpu::TextureView>,
}

struct PaintPlot {
    instances: Vec<StampInstance>,
    wet: Vec<[f32; 8]>,
    times: Vec<super::Paced>,
    pending: Vec<super::PacedStamp>,
    style: super::StrokeStyle,
    carry: super::Carry,
    sealed: bool,
}

impl PaintPlot {
    fn same_pending(&self, pending: &[super::PacedStamp]) -> bool {
        self.pending.len() == pending.len()
            && self.pending.iter().zip(pending).all(|((a, aw, at), (b, bw, bt))| {
                bytemuck::bytes_of(a) == bytemuck::bytes_of(b)
                    && bytemuck::bytes_of(aw) == bytemuck::bytes_of(bw)
                    && at.time_ms.to_bits() == bt.time_ms.to_bits()
                    && at.distance.to_bits() == bt.distance.to_bits()
                    && at.copy == bt.copy
            })
    }

    fn prefix(&self, ops: &[super::Op]) -> usize {
        let [super::Op::Stamps { instances, wet, times, style, .. }] = ops else { return 0 };
        let n = self.instances.len();
        if *style != self.style
            || instances.len() != times.len()
            || instances.len() != wet.len()
            || n > instances.len()
            || (n < instances.len() && !self.sealed)
        {
            return 0;
        }
        let (Some(instances), Some(wet), Some(times)) = (instances.get(..n), wet.get(..n), times.get(..n)) else {
            return 0;
        };
        let pass = |t: &super::Paced| super::wet_pass(t.time_ms, style.preview);
        let same_pass = |[a, b]: &[super::Paced; 2]| pass(a) == pass(b);
        let joins_pending = |times: &[super::Paced]| {
            self.pending.last().zip(times.first()).is_some_and(|((_, _, pending), first)| pass(pending) == pass(first))
        };
        if bytemuck::cast_slice::<_, u8>(instances) == bytemuck::cast_slice::<_, u8>(&self.instances)
            && bytemuck::cast_slice::<_, u8>(wet) == bytemuck::cast_slice::<_, u8>(&self.wet)
            && times.iter().zip(&self.times).all(|(a, b)| a.distance.to_bits() == b.distance.to_bits())
            && joins_pending(times) == joins_pending(&self.times)
            && times.array_windows().map(same_pass).eq(self.times.array_windows().map(same_pass))
        {
            n
        } else {
            0
        }
    }
}

struct MaskPlot {
    stamps: Vec<StampInstance>,
    style: super::StrokeStyle,
    tiles: BTreeMap<(u32, u32), Vec<usize>>,
}

impl MaskPlot {
    fn new(stamps: &[StampInstance], style: super::StrokeStyle, full: IRect) -> Self {
        let mut tiles = BTreeMap::<_, Vec<_>>::new();
        for (i, stamp) in stamps.iter().enumerate() {
            for at in tiles_of(super::quad_reach(stamp).intersect(full), PREVIEW_TILE as u32) {
                tiles.entry(at).or_default().push(i);
            }
        }
        Self { stamps: stamps.to_vec(), style, tiles }
    }

    fn changes(
        &self,
        old: &Self,
        reach: IRect,
        prepared: IRect,
        damage: &PlotRows,
    ) -> Option<(Vec<IRect>, Vec<IRect>)> {
        if self.style != old.style || prepared.is_empty() {
            return None;
        }
        let mut kept = false;
        let (mut reset, mut repaint) = (Vec::new(), Vec::new());
        for (at, next) in &self.tiles {
            let rect = tile_rect(*at, PREVIEW_TILE as u32).intersect(reach);
            let same = rect.intersect(prepared) == rect
                && !damage.overlaps(rect)
                && old.tiles.get(at).is_some_and(|old_list| {
                    next.len() == old_list.len()
                        && next.iter().zip(old_list).all(|(&a, &b)| {
                            self.stamps
                                .get(a)
                                .zip(old.stamps.get(b))
                                .is_some_and(|(a, b)| bytemuck::bytes_of(a) == bytemuck::bytes_of(b))
                        })
                });
            if same {
                kept = true;
            } else {
                reset.push(rect.intersect(prepared));
                repaint.push(rect);
            }
        }
        for at in old.tiles.keys().filter(|at| !self.tiles.contains_key(at)) {
            reset.push(tile_rect(*at, PREVIEW_TILE as u32).intersect(prepared).intersect(reach));
        }
        reset.retain(|r| !r.is_empty());
        kept.then_some((reset, repaint))
    }
}

pub(super) struct WetPreview {
    layer: super::LayerGpu,
    half_layer: Option<wgpu::TextureView>,
    second: super::LayerGpu,
    carry: wgpu::Buffer,
    bounds: IRect,
    layer_id: Option<LayerId>,
    prepared: IRect,
    footprint: PlotRows,
    damage: PlotRows,
    buffers: Option<PlotBuffers>,
    paint_damage: PlotRows,
    mask_damage: IRect,
    mask_base_damage: PlotRows,
    mask_plot: Option<MaskPlot>,
    mask_brush: Option<BrushViews>,
    pub(super) mask_repaint: Option<Vec<IRect>>,
    mask_tiles_kept: usize,
    wet_damage: PlotRows,
    paint_plot: Option<PaintPlot>,
    paint_brush: Option<BrushViews>,
    paint_base_dirty: bool,
    pub(super) paint_prefix: usize,
    plot_limit: u32,
    pub(super) packed_pickup: bool,
    sparse_wet: bool,
    keep_paint_plot: bool,
    pub(super) last_wet_batch: usize,
    pub spare: Option<WetTextures>,
    pub shown: Option<(LayerId, IRect)>,
    pub second_tip: bool,
    active: bool,
    compositing: bool,
}

impl WetPreview {
    fn new(
        gpu: &Gpu,
        layer: &wgpu::Texture,
        second: &wgpu::Texture,
        carry: &wgpu::Buffer,
        room: IRect,
        previous: Option<&Self>,
        step: u32,
    ) -> Option<Self> {
        let memory = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let invalid = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let make = |label, source: &wgpu::Texture| {
            let texture = gpu.texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(room.width(), room.height()),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: source.format(),
                usage: source.usage(),
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            super::LayerGpu { texture, view }
        };
        let layer = make("wet tip paint", layer);
        let second = make("wet tip second", second);
        let half_layer = (step == 2).then(|| {
            let size = sampled_size(room, step);
            gpu.texture(&wgpu::TextureDescriptor {
                label: Some("half resolution wet tip paint"),
                size: extent(size.width(), size.height()),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LAYER_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        });
        let carry = previous.filter(|p| p.carry.size() == carry.size()).map_or_else(
            || {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("wet tip plots"),
                    size: carry.size(),
                    usage: carry.usage(),
                    mapped_at_creation: false,
                })
            },
            |p| p.carry.clone(),
        );
        let invalid = pollster::block_on(invalid.pop());
        let memory = pollster::block_on(memory.pop());
        if let Some(error) = invalid.or(memory) {
            log::warn!("wet tip textures: {error}");
            return None;
        }
        Some(Self {
            layer,
            half_layer,
            second,
            carry,
            bounds: IRect::EMPTY,
            layer_id: None,
            prepared: IRect::EMPTY,
            footprint: PlotRows::default(),
            damage: PlotRows::default(),
            buffers: None,
            paint_damage: PlotRows::default(),
            mask_damage: IRect::EMPTY,
            mask_base_damage: PlotRows::default(),
            mask_plot: None,
            mask_brush: None,
            mask_repaint: None,
            mask_tiles_kept: 0,
            wet_damage: PlotRows::default(),
            paint_plot: None,
            paint_brush: None,
            paint_base_dirty: false,
            paint_prefix: 0,
            plot_limit: super::WET_PLOT_MOST,
            packed_pickup: false,
            sparse_wet: false,
            keep_paint_plot: false,
            last_wet_batch: 0,
            spare: None,
            shown: None,
            second_tip: false,
            active: false,
            compositing: false,
        })
    }

    pub(super) fn textures(&self) -> impl Iterator<Item = &wgpu::Texture> {
        [&self.layer.texture, &self.second.texture]
            .into_iter()
            .chain(self.half_layer.iter().map(wgpu::TextureView::texture))
            .chain(self.spare.iter().flat_map(WetTextures::textures))
    }

    pub(super) fn invalidate_tiles(&mut self) {
        self.prepared = IRect::EMPTY;
    }

    pub(super) fn base_op(&mut self, op: &super::Op, full: IRect) {
        match op {
            // The mask's draws already record their damage. This op only schedules synthesis.
            super::Op::UntipInPlace(_) | super::Op::UntipSecond(_) | super::Op::SecondReached(_) => {}
            super::Op::Stamps { layer, instances, style, second, clear: false, again: false, tip: false, .. }
                if Some(*layer) == self.layer_id && (*second || style.paints_in_place()) =>
            {
                if *second {
                    for stamp in instances {
                        self.mask_base_damage.include(super::quad_reach(stamp).intersect(full));
                    }
                } else {
                    self.paint_base_dirty |= !instances.is_empty();
                }
            }
            _ => self.invalidate_tiles(),
        }
    }

    pub(super) fn remember_paint(
        &mut self,
        instances: Vec<StampInstance>,
        wet: Vec<[f32; 8]>,
        times: Vec<super::Paced>,
        style: super::StrokeStyle,
        carry: Option<&super::Carry>,
        pending: &[super::PacedStamp],
    ) {
        if self.paint_prefix == instances.len() && self.paint_plot.is_some() {
            return;
        }
        self.paint_plot = carry.filter(|_| self.keep_paint_plot).map(|carry| PaintPlot {
            instances,
            wet,
            times,
            pending: pending.to_vec(),
            style,
            carry: carry.plain(),
            sealed: self.last_wet_batch == super::WET_PASS_MOST,
        });
    }
}

fn wet_plot_limit(count: usize, low_memory: bool) -> u32 {
    // Cap the live pickup plots for a long rebuilt tail. The stamp masks still
    // render at canvas resolution and the settled stroke uses its own plots.
    let width = if count >= 2048 {
        384
    } else if low_memory {
        512
    } else {
        1024
    };
    let height = width - width / 4;
    let (mut lo, mut hi) = (4, super::WET_PLOT_MOST.min(width / 8));
    while lo < hi {
        let size = (lo + hi).div_ceil(2);
        if ((width / size) * (height / size)) as usize >= count {
            lo = size;
        } else {
            hi = size - 1;
        }
    }
    lo
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HalfPatch {
    source: [i32; 2],
    dest: [i32; 2],
    size: [u32; 2],
    details: [u32; 2],
}

struct HalfCopy<'a> {
    patch: HalfPatch,
    inputs: [&'a wgpu::Texture; 4],
}

impl HalfCopy<'_> {
    fn run(copies: &[Self], gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, half: &HalfPipelines, wet: &WetTextures) {
        if copies.is_empty() {
            return;
        }
        let mut uniforms = UniformData::default();
        for copy in copies {
            uniforms.push(&copy.patch);
        }
        let device = &gpu.device;
        let buffer =
            super::buffer_init(device, "half resolution wet tiles", &uniforms.data, wgpu::BufferUsages::UNIFORM);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&half.copy);
        let make_bind = |inputs: [&wgpu::Texture; 4]| {
            let [before, grained, amount, shown] = inputs.map(|tex| tex.create_view(&Default::default()));
            let entries = [&before, &grained, &amount, &shown, &wet.before, &wet.grained, &wet.amount, &wet.shown];
            let mut bindings = Vec::with_capacity(9);
            bindings.push(wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(size_of::<HalfPatch>() as u64),
                }),
            });
            bindings.extend(entries.into_iter().enumerate().map(|(i, view)| wgpu::BindGroupEntry {
                binding: i as u32 + 1,
                resource: wgpu::BindingResource::TextureView(view),
            }));
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("half resolution wet tiles"),
                layout: &half.copy_layout,
                entries: &bindings,
            })
        };
        let mut sources = BTreeMap::new();
        let hasher = RandomState::new();
        for (i, copy) in copies.iter().enumerate() {
            let (inputs, bind) =
                sources.entry(hasher.hash_one(copy.inputs)).or_insert_with(|| (copy.inputs, make_bind(copy.inputs)));
            if *inputs != copy.inputs {
                (*inputs, *bind) = (copy.inputs, make_bind(copy.inputs));
            }
            pass.set_bind_group(0, &*bind, &[i as u32 * SLOT as u32]);
            pass.dispatch_workgroups(copy.patch.size[0].div_ceil(8), copy.patch.size[1].div_ceil(8), 1);
        }
    }
}

impl Canvas {
    fn wet_brush_views(&self, style: &super::StrokeStyle) -> BrushViews {
        BrushViews {
            brush: self.brush_bind.clone(),
            full_shape: style.full_shape.and_then(|id| self.full_shapes.view(id)).cloned(),
            full_grain: style.full_grain.and_then(|id| self.full_grains.view(id)).cloned(),
        }
    }

    #[doc(hidden)]
    pub fn set_separate_wet_previews(&mut self, on: bool) {
        self.separate_wet_previews = on;
    }

    #[doc(hidden)]
    pub fn has_separate_wet_preview(&self) -> bool {
        self.wet_preview.as_ref().is_some_and(|p| p.shown.is_some())
    }

    #[doc(hidden)]
    pub fn has_half_wet_preview(&self) -> bool {
        self.wet_preview.as_ref().is_some_and(|p| p.shown.is_some() && p.half_layer.is_some())
    }

    #[doc(hidden)]
    pub fn wet_preview_reuse(&self) -> (usize, usize) {
        self.wet_preview.as_ref().filter(|p| p.shown.is_some()).map_or((0, 0), |p| (p.paint_prefix, p.mask_tiles_kept))
    }

    fn half_pipelines(&self) -> Option<&HalfPipelines> {
        self.pipelines.compute.as_ref()?.wet_textures.as_ref()?.half.as_ref()
    }

    pub(super) fn wet_tip_step(&self, tip: &WetTip) -> u32 {
        if self.selection.is_none() && !self.stamp_by_stamp && self.half_pipelines().is_some() { tip.step() } else { 1 }
    }

    fn wet_preview_fits(&self, reach: IRect, step: u32, carry: u64) -> bool {
        let Some(mask) = self.second_stroke.format.block_copy_size(None) else { return false };
        let pixels = |r: IRect| u64::from(r.width()) * u64::from(r.height());
        let mut bytes = pixels(reach) * u64::from(4 + mask) + carry;
        if step == 2 {
            bytes += pixels(sampled_size(reach, step)) * 4;
        }
        let limit = if self.low_memory() {
            48 << 20
        } else if step == 2 {
            let room = if self.resident_budget == 0 { 128 << 20 } else { self.resident_budget / 16 };
            room.clamp(96 << 20, 128 << 20)
        } else {
            96 << 20
        };
        bytes <= limit
    }

    pub(super) fn begin_wet_preview(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        mut tip: WetTip,
        step: Option<u32>,
    ) -> Option<Smudge> {
        let full = self.full();
        let low_memory = self.low_memory();
        let step = step.unwrap_or_else(|| self.wet_tip_step(&tip));
        if !self.use_wet_textures || self.pipelines.compute.as_ref()?.wet_textures.is_none() {
            return None;
        }
        if self.smudge.is_none() && !self.begin_smudge(gpu, encoder, &tip.style, tip.layer) {
            return None;
        }
        let settled = self.smudge.as_ref().filter(|s| {
            s.layer == tip.layer
                && s.into == s.layer
                && !s.stalled
                && s.apart.is_some()
                && s.carries.len() <= 1
                && s.passed.is_none()
        })?;
        let source = settled.wet_textures.as_ref();
        let layer = &self.layers.get(&settled.into)?.texture;
        let second = self.second_stroke.get(gpu).0;
        let carry = settled.carry.as_ref()?;
        let mut reach = tip.reach;
        let mut largest = tip.largest;
        let (side, amount) = (settled.tile, settled.keeps.amount);
        let pulls = settled.apart.is_some_and(|(style, ..)| style.wet_pull.is_some());
        for (stamp, ..) in &settled.pending {
            let rect = super::in_place_writes(std::slice::from_ref(stamp), full);
            tip.footprint.include(rect);
            tip.damage.include(tip_halo(rect, full));
            reach = reach.union(rect);
            if pulls {
                largest = largest.max(stamp.radius);
                let pickup = plot_reach(stamp, 1, None, full);
                tip.footprint.include(pickup);
                reach = reach.union(pickup);
            }
        }
        let reach = preview_reach(reach, full);
        let wet_fits = |r| WetTextures::fits(sampled_size(r, step), amount, low_memory);
        if reach.is_empty() || !wet_fits(reach) {
            return None;
        }
        if self.wet_preview.as_ref().is_some_and(|p| p.shown.is_some() || p.second_tip) {
            return None;
        }
        let fits = |r: IRect| self.wet_preview_fits(r, step, carry.size());
        if !fits(reach) {
            return None;
        }
        let extra_room = |need: u32, old: u32, full: u32, align: u32| {
            if need <= old { old } else { need.max(old + old / 2).next_multiple_of(align).min(full) }
        };
        if self.wet_preview.as_ref().is_none_or(|p| {
            p.layer.texture.width() < reach.width()
                || p.layer.texture.height() < reach.height()
                || p.half_layer.is_some() != (step == 2)
        }) {
            let dimension = |needed: u32, full: u32| needed.next_multiple_of(256).min(full);
            let room =
                IRect::from_size(dimension(reach.width(), full.width()), dimension(reach.height(), full.height()));
            let grown = self.wet_preview.as_ref().map_or(room, |p| {
                IRect::from_size(
                    extra_room(reach.width(), p.layer.texture.width(), full.width(), 256),
                    extra_room(reach.height(), p.layer.texture.height(), full.height(), 256),
                )
            });
            let room = [grown, room, reach].into_iter().find(|&r| fits(r))?;
            let mut preview = WetPreview::new(gpu, layer, second, carry, room, self.wet_preview.as_ref(), step)?;
            if let Some(old) = self.wet_preview.as_mut() {
                preview.spare = old.spare.take();
                preview.buffers = old.buffers.take();
            }
            self.wet_preview = Some(preview);
        }
        let brush = tip.mask_plot.as_ref().map(|plot| self.wet_brush_views(&plot.style));
        let keep_paint_plot = tip.keep_paint_plot && self.selection.is_none();
        let paint_brush = keep_paint_plot.then(|| self.wet_brush_views(&tip.style));
        let half = self.pipelines.compute.as_ref()?.wet_textures.as_ref()?.half.as_ref().filter(|_| step == 2);
        let preview = self.wet_preview.as_mut()?;
        let mut wet = match preview.spare.take() {
            Some(wet)
                if wet.step == step
                    && wet.before.texture().width().saturating_mul(step) >= reach.width()
                    && wet.before.texture().height().saturating_mul(step) >= reach.height()
                    && wet.zero.width() >= side
                    && wet.has_amount == amount =>
            {
                wet
            }
            spare => {
                preview.invalidate_tiles();
                let room = IRect::from_size(
                    reach.width().next_multiple_of(side).min(full.width()),
                    reach.height().next_multiple_of(side).min(full.height()),
                );
                let grown = spare.as_ref().map_or(room, |w| {
                    IRect::from_size(
                        extra_room(reach.width(), w.before.texture().width() * w.step, full.width(), side),
                        extra_room(reach.height(), w.before.texture().height() * w.step, full.height(), side),
                    )
                });
                let size = [grown, room, reach].into_iter().find(|&r| wet_fits(r))?;
                drop(spare);
                WetTextures::with_step(gpu, size, side, amount, step)?
            }
        };
        let origin = |lo: i32, hi: i32, room: u32, old: i32| {
            let first = preview_ceil((hi - room as i32).max(0)).min(lo);
            let wanted =
                if preview.prepared.is_empty() { preview_floor(lo - (room as i32 - (hi - lo)) / 2) } else { old };
            wanted.clamp(first, lo)
        };
        let room = &preview.layer.texture;
        let x = origin(reach.x0, reach.x1, room.width().min(wet.before.texture().width() * step), preview.bounds.x0);
        let y = origin(reach.y0, reach.y1, room.height().min(wet.before.texture().height() * step), preview.bounds.y0);
        if preview.layer_id != Some(tip.layer) || (preview.bounds.x0, preview.bounds.y0) != (x, y) {
            preview.invalidate_tiles();
        }
        wet.bounds = IRect::new(x, y, reach.x1, reach.y1);
        preview.bounds = wet.bounds;
        preview.layer_id = Some(tip.layer);
        tip.footprint.include(self.synthesis_due.intersect(full));
        tip.footprint.include(self.tip_synthesis.intersect(full));
        preview.footprint = tip.footprint;
        preview.damage = tip.damage;
        let prepared = preview.prepared;
        let diameter = (2.0 * largest).ceil().max(4.0) as u32;
        let plot_limit = wet_plot_limit(tip.plots + settled.pending.len(), low_memory).min(diameter);
        let packed_pickup = plot_limit < diameter.min(super::WET_PLOT_MOST);
        // Packed pickup mixes against the length of the whole pass, even for its first dab.
        let same_pass = tip.paint_prefix == tip.plots;
        let keep_prefix = keep_paint_plot
            && tip.paint_prefix > 0
            && !prepared.is_empty()
            && plot_limit == preview.plot_limit
            && packed_pickup == preview.packed_pickup
            && (same_pass || (!packed_pickup && step == 1 && settled.pending.is_empty()))
            && !preview.sparse_wet
            && !preview.paint_base_dirty
            && paint_brush == preview.paint_brush
            && preview.paint_plot.as_ref().is_some_and(|old| old.same_pending(&settled.pending));
        preview.paint_prefix = if keep_prefix { tip.paint_prefix } else { 0 };
        preview.plot_limit = plot_limit;
        preview.packed_pickup = packed_pickup;
        preview.keep_paint_plot = keep_paint_plot;
        preview.paint_brush = paint_brush;
        preview.paint_base_dirty = false;
        preview.last_wet_batch =
            if keep_prefix && preview.paint_plot.as_ref().is_some_and(|p| p.sealed) { super::WET_PASS_MOST } else { 0 };
        let copy = |encoder: &mut wgpu::CommandEncoder, from, into, rect: IRect| {
            gpu.copy_texture_to_texture(
                encoder,
                copy_at(from, rect.x0, rect.y0),
                copy_at(into, rect.x0 - x, rect.y0 - y),
                extent(rect.width(), rect.height()),
            );
        };
        let paint_damage = std::mem::take(&mut preview.paint_damage);
        for rect in paint_damage.updates(reach, prepared) {
            copy(encoder, layer, &preview.layer.texture, rect);
        }
        let mut mask_damage = std::mem::take(&mut preview.mask_base_damage);
        let mask_changes = match (&tip.mask_plot, &preview.mask_plot) {
            (Some(next), Some(old)) if brush == preview.mask_brush => next.changes(old, reach, prepared, &mask_damage),
            _ => None,
        };
        if mask_changes.is_none() {
            mask_damage.include(preview.mask_damage);
        }
        for rect in mask_damage.updates(reach, prepared) {
            copy(encoder, second, &preview.second.texture, rect);
        }
        let mask_tiles = tip.mask_plot.as_ref().map_or(0, |plot| plot.tiles.len());
        preview.mask_tiles_kept = mask_changes.as_ref().map_or(0, |(_, repaint)| mask_tiles - repaint.len());
        preview.mask_repaint = mask_changes.map(|(reset, repaint)| {
            for rect in reset {
                copy(encoder, second, &preview.second.texture, rect);
            }
            repaint
        });
        preview.mask_plot = tip.mask_plot;
        preview.mask_brush = brush;
        if !keep_prefix
            && pulls
            && let Some(plot) = settled.carries.first().filter(|c| c.passes != 0)
        {
            let offset = u64::from(plot.passes % 2) * (super::rewind::CARRIED_BYTES / 2);
            let bytes = u64::from(plot.plot * plot.plot) * 16;
            encoder.copy_buffer_to_buffer(carry, offset, &preview.carry, offset, bytes);
        }
        let mut wet_damage = std::mem::take(&mut preview.wet_damage);
        if keep_prefix {
            wet_damage.spans.clear();
        }
        let prepared_wet = if preview.sparse_wet { IRect::EMPTY } else { prepared };
        let mut updates = wet_damage.updates(reach, prepared_wet);
        preview.sparse_wet = false;
        if half.is_none() && packed_pickup {
            let rows = preview.footprint.in_rect(reach);
            let pixels =
                |rects: &[IRect]| rects.iter().map(|r| u64::from(r.width()) * u64::from(r.height())).sum::<u64>();
            if pixels(&rows) < pixels(&updates) {
                updates = rows;
                preview.sparse_wet = true;
            }
        }
        let mut copies = Vec::new();
        let mut sample = |rect: IRect, from: [i32; 2], inputs, empty| {
            let scaled = sampled_rect(rect, step);
            if scaled.is_empty() {
                return;
            }
            copies.push(HalfCopy {
                patch: HalfPatch {
                    source: [from[0] + scaled.x0 * 2 - rect.x0, from[1] + scaled.y0 * 2 - rect.y0],
                    dest: [scaled.x0 - x / 2, scaled.y0 - y / 2],
                    size: [scaled.width(), scaled.height()],
                    details: [u32::from(amount), u32::from(empty)],
                },
                inputs,
            });
        };
        for update in updates {
            if let Some(source) = source.filter(|_| tiles_of(update, side).all(|at| settled.tiles.contains_key(&at))) {
                if half.is_some() {
                    sample(
                        update,
                        source.origin_of(update),
                        [
                            source.before.texture(),
                            source.grained.texture(),
                            source.amount.texture(),
                            source.shown.texture(),
                        ],
                        false,
                    );
                } else {
                    source.copy_into(gpu, encoder, &wet, update);
                }
                continue;
            }
            let mut tiles = tiles_of(update, side).peekable();
            while let Some(at) = tiles.next() {
                let bounds = tile_rect(at, side);
                let mut rect = bounds.intersect(update);
                if let Some(tile) = settled.tiles.get(&at) {
                    // A windowed stroke can still own tiles from the same earlier texture.
                    while let Some(&(x, y)) = tiles.peek() {
                        if y != at.1 {
                            break;
                        }
                        let Some(next) = settled.tiles.get(&(x, y)) else { break };
                        if next.origin != [tile.origin[0] + ((x - at.0) * side) as i32, tile.origin[1]]
                            || next.before != tile.before
                            || next.grained != tile.grained
                            || next.amount != tile.amount
                            || next.shown != tile.shown
                        {
                            break;
                        }
                        tiles.next();
                        rect = rect.union(tile_rect((x, y), side).intersect(update));
                    }
                    if half.is_some() {
                        let from = [tile.origin[0] + rect.x0 - bounds.x0, tile.origin[1] + rect.y0 - bounds.y0];
                        sample(
                            rect,
                            from,
                            [
                                &tile.before,
                                tile.grained.as_ref().unwrap_or(&tile.before),
                                tile.amount.as_ref().unwrap_or(&tile.before),
                                tile.shown.as_ref().unwrap_or(&tile.before),
                            ],
                            false,
                        );
                    } else {
                        wet.copy_tile_from(gpu, encoder, tile, bounds, rect);
                    }
                } else if half.is_some() {
                    sample(rect, [rect.x0, rect.y0], [layer; 4], true);
                } else {
                    let [x, y] = wet.origin_of(rect);
                    let from = copy_at(layer, rect.x0, rect.y0);
                    let size = extent(rect.width(), rect.height());
                    for into in [&wet.before, &wet.grained] {
                        gpu.copy_texture_to_texture(encoder, from, copy_at(into.texture(), x, y), size);
                    }
                    wet.clear_tile(gpu, encoder, rect);
                }
            }
        }
        if let Some(half) = half {
            HalfCopy::run(&copies, gpu, encoder, half, &wet);
        }
        let tiles = tiles_of(reach, side).map(|at| (at, wet.tile(tile_rect(at, side).intersect(reach)))).collect();
        preview.prepared = reach;
        preview.mask_damage = tip.mask;
        preview.second_tip = tip.second;
        preview.active = true;
        let scratch = Smudge {
            layer: settled.layer,
            into: settled.into,
            store: None,
            carry: Some(preview.carry.clone()),
            held: None,
            carries: if keep_prefix {
                preview.paint_plot.iter().map(|p| p.carry.plain()).collect()
            } else {
                settled.carries.iter().map(super::Carry::plain).collect()
            },
            resident: settled.resident,
            wet: settled.wet,
            keeps: settled.keeps,
            apart: settled.apart,
            pending: if keep_prefix { Vec::new() } else { settled.pending.clone() },
            pass: None,
            passed: None,
            tiles,
            redraw_tiles: Tiles::new(),
            tile: side,
            window: None,
            may_reside_wet: true,
            wet_textures: Some(wet),
            frag_window: None,
            laid: settled.laid,
            stalled: false,
            synthesized: IRect::EMPTY,
            rewind: None,
            stale: IRect::EMPTY,
            stale_whole: false,
        };
        self.smudge.replace(scratch)
    }

    pub(super) fn end_wet_preview(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, settled: Smudge) -> bool {
        let scratch = self.smudge.replace(settled);
        let (Some(scratch), Some(preview)) = (scratch, self.wet_preview.as_mut()) else { return false };
        preview.active = false;
        preview.spare = scratch.wet_textures;
        let mut rect = scratch.synthesized;
        preview.wet_damage = std::mem::take(&mut preview.footprint);
        if scratch.stalled {
            preview.invalidate_tiles();
            preview.paint_plot = None;
        }
        if !scratch.stalled
            && !rect.is_empty()
            && let Some(sampled) = &preview.half_layer
        {
            let Some(half) =
                self.pipelines.compute.as_ref().and_then(|p| p.wet_textures.as_ref()).and_then(|p| p.half.as_ref())
            else {
                return false;
            };
            let Some(layer) = self.layers.get(&scratch.into) else { return false };
            rect = tip_halo(rect, preview.prepared);
            if rect.is_empty() {
                return false;
            }
            let bounds = preview.bounds;
            let last = sampled_rect(preview.prepared, 2);
            let mut uniforms = UniformData::default();
            let regions: Vec<_> = preview
                .damage
                .in_rect(rect)
                .into_iter()
                .map(|r| {
                    preview.paint_damage.include(r);
                    let offset = uniforms.push(&HalfPatch {
                        source: [bounds.x0, bounds.y0],
                        dest: [r.x0 - bounds.x0, r.y0 - bounds.y0],
                        size: [r.width(), r.height()],
                        details: [(last.x1 - bounds.x0 / 2 - 1) as u32, (last.y1 - bounds.y0 / 2 - 1) as u32],
                    });
                    (offset, r)
                })
                .collect();
            if regions.is_empty() {
                return true;
            }
            let device = &gpu.device;
            let params = super::buffer_init(device, "expand wet tip", &uniforms.data, wgpu::BufferUsages::UNIFORM);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("expand wet tip"),
                layout: &half.expand_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &params,
                            offset: 0,
                            size: NonZeroU64::new(size_of::<HalfPatch>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&layer.view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(sampled) },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&preview.layer.view),
                    },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&half.expand);
            for (offset, r) in regions {
                pass.set_bind_group(0, &bind, &[offset]);
                pass.dispatch_workgroups(r.width().div_ceil(8), r.height().div_ceil(8), 1);
            }
        }
        if !scratch.stalled && !rect.is_empty() {
            preview.shown = Some((scratch.layer, rect));
            self.dirty = self.dirty.union(rect);
        }
        !scratch.stalled
    }

    pub(super) fn wet_preview_active(&self) -> bool {
        self.wet_preview.as_ref().is_some_and(|p| p.active)
    }

    pub(super) fn wet_synthesis_rows(&self, rect: IRect) -> Option<Vec<IRect>> {
        let preview = self.wet_preview.as_ref().filter(|p| p.active)?;
        if preview.half_layer.is_some() {
            return Some(preview.damage.in_rect(rect).into_iter().map(|r| tip_halo(r, rect)).collect());
        }
        let rows = preview.footprint.in_rect(rect);
        let area = |r: IRect| u64::from(r.width()) * u64::from(r.height());
        (preview.sparse_wet || rows.iter().copied().map(area).sum::<u64>() * 2 < area(rect)).then_some(rows)
    }

    pub(super) fn half_preview_rect(&self) -> Option<IRect> {
        self.wet_preview.as_ref().filter(|p| p.active && p.half_layer.is_some()).map(|p| p.prepared)
    }

    pub(super) fn wet_plot_side(&self) -> u32 {
        self.wet_preview.as_ref().filter(|p| p.active).map_or(super::WET_PLOT_MOST, |p| p.plot_limit)
    }

    pub(super) fn wet_second<'a>(&'a self, gpu: &Gpu) -> (&'a wgpu::Texture, &'a wgpu::TextureView) {
        match self.wet_preview.as_ref().filter(|p| p.active) {
            Some(p) => (&p.second.texture, &p.second.view),
            None => self.second_stroke.get(gpu),
        }
    }

    pub(super) fn wet_preview_bounds(&self) -> Option<IRect> {
        self.wet_preview.as_ref().filter(|p| p.active).map(|p| p.bounds)
    }

    pub(super) fn composite_source(&self, layer: LayerId) -> Option<(&wgpu::TextureView, [i32; 2])> {
        if let Some(preview) = self.wet_preview.as_ref().filter(|p| p.compositing)
            && preview.shown.is_some_and(|(painted, _)| painted == layer)
        {
            return Some((&preview.layer.view, [preview.bounds.x0, preview.bounds.y0]));
        }
        self.layers.get(&layer).map(|layer| (&layer.view, [0; 2]))
    }

    pub(super) fn composite_with_tip(
        &mut self,
        gpu: &Gpu,
        doc: &super::Document,
        encoder: &mut wgpu::CommandEncoder,
        uniforms: &mut UniformData,
        rect: IRect,
    ) {
        let Some(inside) = self
            .wet_preview
            .as_ref()
            .and_then(|p| p.shown.map(|(layer, shown)| (layer, shown.intersect(rect))))
            .filter(|(layer, r)| !r.is_empty() && self.layers.contains_key(layer))
            .map(|(_, r)| r)
        else {
            self.composite(gpu, doc, encoder, uniforms, rect);
            return;
        };
        for band in super::filter_layers::around(rect, inside) {
            self.composite(gpu, doc, encoder, uniforms, band);
        }
        if let Some(preview) = &mut self.wet_preview {
            preview.compositing = true;
        }
        self.composite(gpu, doc, encoder, uniforms, inside);
        if let Some(preview) = &mut self.wet_preview {
            preview.compositing = false;
        }
    }
}

/// What a dispatch of a smudge stroke runs.
#[derive(Clone, Copy)]
pub(super) enum Pipe {
    Carry,
    Dull,
    BlurDown,
    BlurAcross,
    Deposit,
    /// A run of a pass's stamps laid at once (see `cs_deposit_run`).
    DepositRun,
    Synthesize,
    WetPlots,
}

/// A piece of a smudge stroke's work, done in one window: its dispatches in order (each with which
/// of its uniforms it reads, the window's fields filled in where it is laid, and its workgroups),
/// the pass of wet paint they read (an offset in its uniforms), the pixels they read and write,
/// whether they change the layer or what the stroke keeps, and which of a symmetry's copies of the
/// stroke it lays (whose carry it works in, see `Carry`).
pub(super) struct Piece {
    pub uniforms: Vec<SmudgeUniform>,
    pub dispatches: Vec<(Pipe, usize, [u32; 2])>,
    pub listed: u32,
    pub reach: IRect,
    pub writes: IRect,
    pub work: bool,
    pub kept: bool,
    pub carry: usize,
}

impl Piece {
    /// What of its copy's carry the piece reads from that copy's stamps before (its first dispatch
    /// to work in the carry: those after read what it left), and what of it the copy's next stamp
    /// reads once it is laid (none: as before); none if it doesn't work in a carry (paint laid apart
    /// put together).
    pub(super) fn carry_use(&self) -> Option<(Kept, Option<Kept>)> {
        let mut used: Option<(Kept, Option<Kept>)> = None;
        for &(pipe, which, _) in &self.dispatches {
            let Some(u) = self.uniforms.get(which) else { continue };
            let from_before = u.kept >= 0;
            let (needs, leaves) = match pipe {
                Pipe::Carry => {
                    (if from_before { Kept::Cells(u.kept) } else { Kept::Nothing }, Some(Kept::Cells(u.half)))
                }
                Pipe::WetPlots => {
                    let needs = if from_before {
                        Kept::Plot { which: u.index.min(1), texels: u.carried * u.carried }
                    } else {
                        Kept::Nothing
                    };
                    (needs, Some(Kept::Plot { which: 1 - u.index.min(1), texels: u.plot * u.plot }))
                }
                Pipe::Dull | Pipe::BlurDown | Pipe::BlurAcross | Pipe::Deposit | Pipe::DepositRun => {
                    (Kept::Nothing, None)
                }
                Pipe::Synthesize => continue,
            };
            used = Some(match used {
                Some((first, last)) => (first, leaves.or(last)),
                None => (needs, leaves),
            });
        }
        used
    }
}

/// Bytes a row of a window `width` pixels wide takes (rows start at multiples of [`PLACEMENT`]).
pub(super) fn row_bytes(width: u32) -> u32 {
    (width.max(1) * 4).div_ceil(PLACEMENT) * PLACEMENT
}

/// The window laid over `reach`: from a column a copy can start at (see [`PLACEMENT`]), so that each
/// tile's part of it (tiles start on such columns) starts at a multiple of it, as its rows do.
pub(super) fn window_reach(reach: IRect) -> IRect {
    if reach.is_empty() {
        return reach;
    }
    let step = (PLACEMENT / 4) as i32;
    IRect { x0: reach.x0 - reach.x0.rem_euclid(step), ..reach }
}

/// Bytes a window over `reach` takes as the stroke's work is cut into windows: its pixels, rows
/// 256 bytes apart (one laid in buffers takes a little more, see [`window_reach`]).
fn window_bytes(reach: IRect) -> u64 {
    u64::from((reach.width().max(1) * 4).div_ceil(256) * 256) * u64::from(reach.height().max(1))
}

/// Bytes a window laid in buffers over `reach` takes, rows [`row_bytes`] apart.
fn laid_bytes(reach: IRect) -> u64 {
    u64::from(row_bytes(reach.width())) * u64::from(reach.height().max(1))
}

/// Where `r` (within the window over `reach`) starts in the window's buffers, bytes.
fn in_window(reach: IRect, r: IRect) -> u64 {
    u64::from(row_bytes(reach.width())) * u64::from(r.y0.abs_diff(reach.y0)) + 4 * u64::from(r.x0.abs_diff(reach.x0))
}

/// The pixels the shader's `layer_at` reads for canvas points from `lo` to `hi` (bilinear, with a
/// pixel to spare each way for rounding), as it holds them to the canvas `full`.
fn read_reach(lo: Vec2, hi: Vec2, full: IRect) -> IRect {
    if !lo.is_finite() || !hi.is_finite() || full.is_empty() {
        return full;
    }
    let held = |v: f32, least: i32, most: i32| (v as i32).clamp(least, most);
    let (last_x, last_y) = (full.x1 - 1, full.y1 - 1);
    IRect::new(
        held((lo.x - 0.5).floor() - 1.0, full.x0, last_x),
        held((lo.y - 0.5).floor() - 1.0, full.y0, last_y),
        held((hi.x - 0.5).floor() + 2.0, full.x0, last_x) + 1,
        held((hi.y - 0.5).floor() + 2.0, full.y0, last_y) + 1,
    )
}

/// The pixels `cs_carry` reads for the cells `[i0, i1)` across and `[j0, j1)` down of a stamp's
/// window (`half` cells each way of its middle, at `anchor`, `scale` canvas pixels a cell).
fn carry_reach(u: &SmudgeUniform, [i0, j0, i1, j1]: [u32; 4], full: IRect) -> IRect {
    let at = |i: u32| (i as f32 - u.half as f32 + 0.5) * u.scale;
    let lo = Vec2::new(u.pick[0] + at(i0), u.pick[1] + at(j0));
    let hi = Vec2::new(u.pick[0] + at(i1.max(i0 + 1) - 1), u.pick[1] + at(j1.max(j0 + 1) - 1));
    read_reach(lo, hi, full)
}

/// The stamp point a plot's texel `i` stands for, in a plot `n` texels a side (as the shader's
/// `plot_t`).
fn plot_t(i: u32, n: u32) -> f32 {
    let n = n.max(1) as f32;
    ((i as f32 + 0.5) / n * 2.0 - 1.0) * (1.0 + 1.0 / n)
}

/// The pixels `cs_wet_plots` reads under a pass's stamp `s` for the texels `[i0, i1)` across and
/// `[j0, j1)` down of a plot `n` a side, or all of them (`None`: then by the stamp's reach
/// whatever its turn, the GPU's turn being near enough).
pub(super) fn plot_reach(s: &StampInstance, n: u32, texels: Option<[u32; 4]>, full: IRect) -> IRect {
    let ([x, y], radius, angle, roundness) = (s.center, s.radius.max(0.5), s.angle, s.roundness);
    let center = Vec2::new(x, y);
    // a little more than the turn's error at the size (the GPU's sine is coarse)
    let spare = 1.0 + radius * roundness.max(1.0) / 256.0;
    let Some([i0, j0, i1, j1]) = texels else {
        let r = radius * roundness.max(1.0) * std::f32::consts::SQRT_2 + spare;
        return read_reach(center - Vec2::new(r, r), center + Vec2::new(r, r), full);
    };
    let (sin, cos) = angle.sin_cos();
    let mut lo = Vec2::new(f32::INFINITY, f32::INFINITY);
    let mut hi = Vec2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for tx in [plot_t(i0, n), plot_t(i1.max(i0 + 1) - 1, n)] {
        for ty in [plot_t(j0, n), plot_t(j1.max(j0 + 1) - 1, n)] {
            let (lx, ly) = (tx * radius, ty * radius * roundness);
            let p = Vec2::new(x + lx * cos - ly * sin, y + lx * sin + ly * cos);
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
    }
    read_reach(lo - Vec2::new(spare, spare), hi + Vec2::new(spare, spare), full)
}

/// The end of the longest run `[from, end)` within `[from, hi)` that `fits` takes (one at least),
/// `fits` taking any run within one it takes.
pub(super) fn longest(from: u32, hi: u32, fits: impl Fn(u32, u32) -> bool) -> u32 {
    let (mut good, mut bad) = (from + 1, hi.max(from + 1) + 1);
    while good + 1 < bad {
        let mid = good + (bad - good) / 2;
        if fits(from, mid) {
            good = mid;
        } else {
            bad = mid;
        }
    }
    good
}

/// `[lo, hi)` cut into runs from its start, each the longest `fits` takes.
fn runs(lo: u32, hi: u32, fits: impl Fn(u32, u32) -> bool) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut from = lo;
    while from < hi {
        let end = longest(from, hi, &fits);
        out.push((from, end));
        from = end;
    }
    out
}

/// The tiles `side` pixels across that `rect` (canvas pixels, none negative) touches.
pub(super) fn tiles_of(rect: IRect, side: u32) -> impl Iterator<Item = (u32, u32)> {
    let side = side.max(1);
    let (x0, y0) = (rect.x0.max(0).unsigned_abs() / side, rect.y0.max(0).unsigned_abs() / side);
    let (x1, y1) = (rect.x1.max(1).unsigned_abs().div_ceil(side), rect.y1.max(1).unsigned_abs().div_ceil(side));
    let rows = if rect.is_empty() { 0..0 } else { y0..y1 };
    rows.flat_map(move |y| (x0..x1).map(move |x| (x, y)))
}

/// Where the tile at `(x, y)` of tiles `side` pixels across lies (canvas pixels).
pub(super) fn tile_rect((x, y): (u32, u32), side: u32) -> IRect {
    let at = |n: u32| i32::try_from(n.saturating_mul(side)).unwrap_or(i32::MAX);
    IRect::new(at(x), at(y), at(x + 1), at(y + 1))
}

/// A buffer for a window.
fn window_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A copy from or into a window buffer of rows `row` bytes apart, starting `offset` bytes in.
fn in_buffer(buffer: &wgpu::Buffer, offset: u64, row: u32, rows: u32) -> wgpu::TexelCopyBufferInfo<'_> {
    wgpu::TexelCopyBufferInfo {
        buffer,
        layout: wgpu::TexelCopyBufferLayout { offset, bytes_per_row: Some(row), rows_per_image: Some(rows.max(1)) },
    }
}

impl Canvas {
    /// The most a smudge stroke's window may take: what a buffer may be and a binding may hold.
    pub(super) fn smudge_room_for(device: &wgpu::Device) -> u64 {
        let limits = device.limits();
        limits.max_storage_buffer_binding_size.min(limits.max_buffer_size)
    }

    /// Whether a window over `reach` fits a binding, as it would for the open smudge stroke (its
    /// amount buffer can take two halves), within `most` bytes; and laid in buffers, rows
    /// [`row_bytes`] apart, within what a binding holds. (Its rows take up to twice its pixels', 256
    /// bytes apart: work cut close to what a binding holds by those alone wasn't laid.)
    fn window_fits(&self, reach: IRect, most: u64) -> bool {
        let halves = self.smudge.as_ref().map_or(1, |s| s.keeps.halves());
        window_bytes(reach).saturating_mul(halves) <= most
            && laid_bytes(reach).saturating_mul(halves) <= self.smudge_room
    }

    /// Whether a piece reaching `reach` can be laid in a window of its own.
    pub(super) fn fits_window(&self, reach: IRect) -> bool {
        self.window_fits(reach, self.smudge_most)
    }

    /// A smudge stamp's work (its uniform `u`, laying down over `bbox`): what the brush carries
    /// picked up, blurred if it `blurs`, and laid down. A stamp reaching further than a window holds
    /// picks up a band of rows of what it carries at a time, and lays down a band of rows at a time.
    pub(super) fn smudge_pieces(&self, u: SmudgeUniform, bbox: IRect, blurs: bool) -> Vec<Piece> {
        let full = self.full();
        let n = 2 * u.half.unsigned_abs() + 1;
        let cells = n.div_ceil(8);
        let blur = [(Pipe::BlurDown, 0, [cells, cells]), (Pipe::BlurAcross, 0, [cells, cells])];
        let blur = if blurs { &blur[..] } else { &[] };
        let piece = |uniform, dispatches: Vec<_>, reach, writes: IRect| Piece {
            uniforms: vec![uniform],
            dispatches,
            listed: 0,
            reach,
            writes,
            work: !writes.is_empty(),
            kept: false,
            carry: 0,
        };
        let reach = carry_reach(&u, [0, 0, n, n], full).union(bbox);
        // what it carries made one colour, a workgroup's work
        let dull = if u.dull > 0.0 { &[(Pipe::Dull, 0, [1, 1])][..] } else { &[] };
        if self.fits_window(reach) {
            let mut dispatches = vec![(Pipe::Carry, 0, [cells, cells])];
            dispatches.extend_from_slice(dull);
            dispatches.extend_from_slice(blur);
            dispatches.push((Pipe::Deposit, 0, [bbox.width().div_ceil(8), bbox.height().div_ceil(8)]));
            return vec![piece(u, dispatches, reach, bbox)];
        }
        let band = |j0, j1| carry_reach(&u, [0, j0, n, j1], full);
        let mut pieces: Vec<Piece> = runs(0, n, |j0, j1| self.fits_window(band(j0, j1)))
            .into_iter()
            .map(|(j0, j1)| {
                let carry = vec![(Pipe::Carry, 0, [cells, (j1 - j0).div_ceil(8)])];
                piece(SmudgeUniform { part: part(0, j0, 255, j1), ..u }, carry, band(j0, j1), IRect::EMPTY)
            })
            .collect();
        if !dull.is_empty() {
            pieces.push(piece(u, dull.to_vec(), IRect::EMPTY, IRect::EMPTY));
        }
        if blurs {
            pieces.push(piece(u, blur.to_vec(), IRect::EMPTY, IRect::EMPTY));
        }
        pieces.extend(self.bands(Pipe::Deposit, u, bbox, (true, false), 0));
        pieces
    }

    /// Each smudge stamp's work (its uniform, where it lays down, whether it blurs, and which of a
    /// symmetry's copies of the stroke it is on) as [`Canvas::smudge_pieces`] cuts it.
    pub(super) fn smudged_pieces(&self, laid: Vec<(SmudgeUniform, IRect, bool, usize)>) -> Vec<Piece> {
        laid.into_iter()
            .flat_map(|(uniform, bbox, blurs, copy)| {
                self.smudge_pieces(uniform, bbox, blurs).into_iter().map(move |piece| Piece { carry: copy, ..piece })
            })
            .collect()
    }

    /// A dispatch over `rect` (its uniform `u`, reading only the pixels it writes), in bands of rows
    /// that each fit a window: what it changes, the layer (`work`) or what the stroke keeps
    /// (`kept`), and the pass of wet paint it reads.
    pub(super) fn bands(
        &self,
        pipe: Pipe,
        u: SmudgeUniform,
        rect: IRect,
        (work, kept): (bool, bool),
        listed: u32,
    ) -> Vec<Piece> {
        let band = |a: u32, b: u32| {
            let at = |n: u32| rect.y0.saturating_add(i32::try_from(n).unwrap_or(i32::MAX));
            IRect::new(rect.x0, at(a), rect.x1, at(b))
        };
        runs(0, rect.height(), |a, b| self.fits_window(band(a, b)))
            .into_iter()
            .map(|(a, b)| {
                let r = band(a, b);
                Piece {
                    uniforms: vec![SmudgeUniform { bbox: [r.x0, r.y0, r.x1, r.y1], ..u }],
                    dispatches: vec![(pipe, 0, [r.width().div_ceil(8), r.height().div_ceil(8)])],
                    listed,
                    reach: r,
                    writes: r,
                    work,
                    kept,
                    carry: 0,
                }
            })
            .collect()
    }

    /// A pass of wet paint of one stamp `s` reaching further than a window holds (`pass` as one
    /// piece: its plots, then the stamp): the plot made a block of texels at a time, each block
    /// as big as fits, then the stamp laid a band of rows at a time.
    pub(super) fn wet_stamp_pieces(&self, s: &StampInstance, pass: Piece, changes: (bool, bool)) -> Vec<Piece> {
        let full = self.full();
        let Some(&plots) = pass.uniforms.first() else { return Vec::new() };
        let n = plots.plot.max(1);
        let blocks = |side: u32| {
            let count = n.div_ceil(side);
            (0..count).flat_map(move |y| {
                (0..count).map(move |x| [x * side, y * side, ((x + 1) * side).min(n), ((y + 1) * side).min(n)])
            })
        };
        let fit = |side| blocks(side).all(|b| self.fits_window(plot_reach(s, n, Some(b), full)));
        let mut side = n;
        while side > 1 && !fit(side) {
            side = side.div_ceil(2);
        }
        // a stamp no block of fits (none could be that big): as it is
        if !fit(side) {
            return vec![pass];
        }
        let mut pieces: Vec<Piece> = blocks(side)
            .map(|b| {
                let [x0, y0, x1, y1] = b;
                Piece {
                    uniforms: vec![SmudgeUniform { part: part(x0, y0, x1, y1), ..plots }],
                    dispatches: vec![(Pipe::WetPlots, 0, [(x1 - x0).div_ceil(8), (y1 - y0).div_ceil(8)])],
                    listed: pass.listed,
                    reach: plot_reach(s, n, Some(b), full),
                    writes: IRect::EMPTY,
                    work: false,
                    kept: false,
                    carry: pass.carry,
                }
            })
            .collect();
        if let Some(&stamp) = pass.uniforms.get(1) {
            let [x0, y0, x1, y1] = stamp.bbox;
            let bands = self.bands(Pipe::Deposit, stamp, IRect::new(x0, y0, x1, y1), changes, pass.listed);
            pieces.extend(bands.into_iter().map(|band| Piece { carry: pass.carry, ..band }));
        }
        pieces
    }

    pub(super) fn lay_stamp_tiles(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        params: &mut UniformData,
        brush: (&wgpu::BindGroup, Option<&wgpu::TextureView>),
        stamps: impl ExactSizeIterator<Item = (SmudgeUniform, IRect, [f32; 3])>,
    ) -> Option<IRect> {
        let pipeline = self.pipelines.compute.as_ref()?.wet_textures.as_ref()?.tiled.as_ref()?;
        let limit = gpu.device.limits().max_storage_buffer_binding_size;
        if stamps.len() * super::WET_STAMP_FLOATS * 4 > limit as usize {
            return None;
        }
        let mut packed = Vec::with_capacity(stamps.len());
        let mut boxes = Vec::with_capacity(stamps.len());
        let mut head = None;
        let mut reach = IRect::EMPTY;
        for (u, rect, mix) in stamps {
            head.get_or_insert(u);
            packed.push(super::wet_stamp(&u, mix, [u.paint[0], u.paint[1], u.paint[2]]));
            boxes.push(rect);
            reach = reach.union(rect);
        }
        let step = if self.half_preview_rect().is_some() { 2 } else { 1 };
        if reach.is_empty() || (step == 1 && !self.fits_window(reach)) {
            return None;
        }
        let head = head?;
        if head.count > 0 {
            let cells = u64::from(head.plot).pow(2) * u64::from(head.count + head.count.div_ceil(16) + 1);
            if cells > super::WET_PLOTS_TEXELS {
                return None;
            }
            for block in packed.chunks_mut(16) {
                let transmission = block.iter().map(|w| w[5] * (1.0 - w[6])).product();
                if let Some(first) = block.first_mut() {
                    first[30] = transmission;
                }
            }
        }
        let max_words = u32::try_from(limit / 4).unwrap_or(u32::MAX);
        let grid = sampled_rect(reach, step);
        let list = |side| super::stamp_tiles(boxes.iter().map(|&r| sampled_rect(r, step)), 0, grid, 0, side, max_words);
        // Small tiles let the live, sampled preview skip dabs outside its workgroup.
        let (side, mut words) = (step == 2)
            .then(|| list(8).map(|words| (8, words)))
            .flatten()
            .or_else(|| list(super::RULE_TILE).map(|words| (super::RULE_TILE, words)))?;
        let mut groups = [grid.width().div_ceil(8), grid.height().div_ceil(8)];
        let tiles = grid.width().div_ceil(side) * grid.height().div_ceil(side);
        let counts = words.get(4..4 + 2 * tiles as usize)?.as_chunks::<2>().0.iter();
        let occupied = counts.clone().filter(|[_, count]| *count > 0).count() as u32;
        let groups_per_tile = (side / 8).pow(2);
        if occupied * groups_per_tile < groups[0] * groups[1]
            && occupied <= gpu.device.limits().max_compute_workgroups_per_dimension
            && words.len() + occupied as usize <= max_words as usize
        {
            let list: Vec<_> = counts.enumerate().filter_map(|(i, [_, n])| (*n > 0).then_some(i as u32)).collect();
            let offset = words.len() as u32;
            *words.get_mut(3)? = offset;
            words.extend(list);
            groups = [occupied, groups_per_tile];
        }
        let stamps: &[u8] = bytemuck::cast_slice(&packed);
        let tiles: &[u8] = bytemuck::cast_slice(&words);
        let slot = &mut self.wet_preview.as_mut()?.buffers;
        // Queue writes precede the whole submission. Two passes in it need distinct ranges.
        if slot.as_ref().is_none_or(|s| {
            s.render == self.renders || s.stamps.size() < stamps.len() as u64 || s.tiles.size() < tiles.len() as u64
        }) {
            *slot = Some(PlotBuffers::new(
                &gpu.device,
                &pipeline.layout,
                [stamps.len() as u64, tiles.len() as u64],
                self.renders,
            ));
        }
        let buffers = slot.as_mut()?;
        buffers.render = self.renders;
        gpu.queue.write_buffer(&buffers.stamps, 0, stamps);
        gpu.queue.write_buffer(&buffers.tiles, 0, tiles);
        let bind = buffers.bind.clone();
        let piece = Piece {
            uniforms: vec![SmudgeUniform {
                bbox: [reach.x0, reach.y0, reach.x1, reach.y1],
                run: [0, 0, 0, side.trailing_zeros()],
                ..head
            }],
            dispatches: vec![(Pipe::DepositRun, 0, groups)],
            listed: 0,
            reach,
            writes: reach,
            work: false,
            kept: true,
            carry: 0,
        };
        self.lay_window(gpu, encoder, params, &[piece], reach, brush, Some(&bind)).then_some(reach)
    }

    /// Lays `pieces` in order, as many together in one window as fit: through the brush images
    /// `brush` and a dual brush's `second`.
    pub(super) fn lay_pieces(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        params: &mut UniformData,
        pieces: &[Piece],
        (brush, second): (&wgpu::BindGroup, Option<&wgpu::TextureView>),
    ) {
        self.ready_asides(gpu, pieces);
        let together = self.smudge_most.min(TOGETHER_MOST);
        let area = |r: IRect| u64::from(r.width()) * u64::from(r.height());
        let mut from = 0;
        while let Some(first) = pieces.get(from) {
            let mut reach = first.reach;
            let mut to = from + 1;
            while let Some(next) = pieces.get(to) {
                let both = reach.union(next.reach);
                // together while small, or (a big brush's pass, and its paint put together after)
                // where one window over both copies no more than one over each would: each window
                // copies the layer and every tile it keeps in and out, a copy at a time
                let overlapping = area(both) <= area(reach) + area(next.reach) && self.fits_window(both);
                if !self.window_fits(both, together) && !overlapping {
                    break;
                }
                reach = both;
                to += 1;
            }
            let Some(lot) = pieces.get(from..to) else { return };
            if !self.lay_window(gpu, encoder, params, lot, reach, (brush, second), None) {
                return;
            }
            from = to;
        }
    }

    /// Lays `pieces` in one window over `reach`; false when it couldn't be made (the stroke then
    /// lays nothing more).
    fn lay_window(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        params: &mut UniformData,
        pieces: &[Piece],
        reach: IRect,
        (brush, second): (&wgpu::BindGroup, Option<&wgpu::TextureView>),
        stamp_tiles: Option<&wgpu::BindGroup>,
    ) -> bool {
        // without compute passes, in fragment passes (see `fragments`)
        if self.pipelines.compute.is_none() {
            return self.lay_window_in_fragments(gpu, encoder, params, pieces, reach, (brush, second));
        }
        let reach = if reach.is_empty() { IRect::new(0, 0, 1, 1) } else { reach }.intersect(self.full());
        self.windows_laid += 1;
        // laid out so that copies into it start where any API places them, where a binding holds
        // that (else as it is, its tiles' parts copied in a row at a time: only a window close to
        // the most a binding holds is that big)
        let step = if self.half_preview_rect().is_some() { 2 } else { 1 };
        let room = self.smudge_room;
        let halves = self.smudge.as_ref().map_or(1, |s| s.keeps.halves());
        let fits = |r: IRect| step == 2 || laid_bytes(r).saturating_mul(halves) <= room;
        let reach = Some(window_reach(reach)).filter(|r| fits(*r)).unwrap_or(reach);
        if self.wet_preview_active()
            && let Some(smudge) = self.smudge.as_mut()
            && (smudge.stalled || smudge.wet_textures.as_ref().is_none_or(|wet| wet.bounds.intersect(reach) != reach))
        {
            smudge.stalled = true;
            return false;
        }
        // past what a binding holds (a piece the stroke couldn't cut smaller): not laid
        if reach.is_empty() || !fits(reach) {
            log::error!("smudging: {} by {} pixels is past what a binding holds", reach.width(), reach.height());
            return true;
        }
        let each: Vec<IRect> = pieces.iter().map(|p| p.writes.intersect(reach)).collect();
        let writes = each.iter().fold(IRect::EMPTY, |r, w| r.union(*w));
        let (work, kept) = pieces.iter().fold((false, false), |(w, k), p| (w || p.work, k || p.kept));
        if let Some(preview) = self.wet_preview.as_mut().filter(|p| !p.prepared.is_empty()) {
            for piece in pieces.iter().filter(|p| p.work) {
                preview.paint_damage.include(piece.writes.intersect(reach));
            }
            if !preview.active && (work || kept) {
                preview.wet_damage.include(writes);
                preview.paint_base_dirty = true;
            }
        }
        let count: usize = pieces.iter().map(|p| p.uniforms.len()).sum();
        self.smudge_uniform_room(gpu, params, count + 1);
        // the layer as it was is read by a glaze, paint laid apart and paint put together, else
        // not filled in
        let before = pieces.iter().any(|p| {
            p.uniforms.iter().any(|u| u.source_before == 1 || u.laid_apart == 2)
                || p.dispatches.iter().any(|d| matches!(d.0, Pipe::Synthesize))
        });
        // Paint laid apart uses the saved layer and the stroke's own colour and coverage.
        // If the final synthesis writes every pixel we copy back, it can write into an empty
        // work buffer. A selection can leave holes, so keep those pixels from the layer.
        let rebuilds_work = pieces.iter().all(|p| p.uniforms.iter().all(|u| u.mode == 1 && u.laid_apart == 2))
            && (!work
                || (self.selection.is_none()
                    && pieces.last().is_some_and(|p| {
                        p.writes == writes && matches!(p.dispatches.as_slice(), [(Pipe::Synthesize, _, _)])
                    })));
        self.keep_for_tip(gpu, encoder, writes);
        let resident_textures = self.wet_preview_active() || self.reserve_wet_region(gpu, encoder, reach);
        let ready = if resident_textures {
            self.wet_textures_in(gpu, encoder, reach, &each)
        } else {
            self.window_in(gpu, encoder, reach, &each, before, !rebuilds_work)
        };
        if !ready {
            return false;
        }
        let from_image = pieces.iter().any(|p| p.uniforms.iter().any(|u| u.source_image == 1));
        let paper = self.paper_look();
        let Some(smudge) = self.smudge.as_mut() else { return false };
        // (never begun without them: see `Canvas::smudges`)
        let Some(compute) = self.pipelines.compute.as_ref() else { return false };
        let Some(carry) = smudge.carry.as_ref() else { return false };
        // where the carry goes from one of a symmetry's copies to another's
        let (overs, resident) = super::carry_hand_overs(smudge.resident, pieces);
        let mut overs = overs.into_iter().peekable();
        let uniform = |binding, buffer, size| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: NonZeroU64::new(size),
            }),
        };
        let spare = &self.smudge_spare;
        let view = |binding, tex| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(tex) };
        let buffers = [&self.smudge_params, carry, &self.wet_params];
        let (bind, pipelines) = if let (Some(wet), Some(pipelines)) = (&mut smudge.wet_textures, &compute.wet_textures)
        {
            let layer_view = if let Some(preview) = self.wet_preview.as_ref().filter(|p| p.active) {
                preview.half_layer.as_ref().unwrap_or(&preview.layer.view)
            } else if let Some(layer) = self.layers.get(&smudge.into) {
                &layer.view
            } else {
                return false;
            };
            let views = [
                layer_view,
                second.unwrap_or(&wet.before),
                smudge.passed.as_ref().map_or(&wet.before, |p| &p.1),
                if from_image { &self.composite_view } else { &wet.before },
                &self.paper_view,
            ];
            if wet.bind.as_ref().is_none_or(|bind| !bind.buffers.iter().eq(buffers) || !bind.views.iter().eq(views)) {
                let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("resident wet paint"),
                    layout: &pipelines.layout,
                    entries: &[
                        uniform(0, buffers[0], SMUDGE_UNIFORM_SIZE),
                        view(1, views[0]),
                        wgpu::BindGroupEntry { binding: 2, resource: carry.as_entire_binding() },
                        view(3, &wet.grained),
                        view(4, &wet.amount),
                        uniform(5, buffers[2], super::WET_PASS_SIZE),
                        view(6, views[1]),
                        view(7, &wet.before),
                        view(8, views[2]),
                        view(9, views[3]),
                        view(10, &wet.shown),
                        view(11, views[4]),
                    ],
                });
                wet.bind = Some(WetBind { buffers: buffers.map(Clone::clone), views: views.map(Clone::clone), group });
            }
            let Some(bind) = &wet.bind else { return false };
            (bind.group.clone(), Some(pipelines))
        } else {
            let Some(window) = smudge.window.as_ref() else { return false };
            let before_view = &window.before_view;
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("smudge"),
                layout: &compute.smudge_layout,
                entries: &[
                    uniform(0, buffers[0], SMUDGE_UNIFORM_SIZE),
                    wgpu::BindGroupEntry { binding: 1, resource: window.work.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: carry.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: window.grained.as_ref().unwrap_or(&spare[0]).as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: window.amount.as_ref().unwrap_or(&spare[1]).as_entire_binding(),
                    },
                    uniform(5, buffers[2], super::WET_PASS_SIZE),
                    view(6, second.unwrap_or(before_view)),
                    view(7, before_view),
                    view(8, smudge.passed.as_ref().map_or(before_view, |p| &p.1)),
                    view(9, if from_image { &self.composite_view } else { before_view }),
                    view(11, &self.paper_view),
                ],
            });
            (bind, None)
        };
        let stride = row_bytes(reach.width()) / 4;
        let origin = smudge.wet_textures.as_ref().map_or([reach.x0, reach.y0], |w| [w.bounds.x0, w.bounds.y0]);
        let target_origin =
            self.wet_preview.as_ref().filter(|p| p.active).map_or([0; 2], |p| [p.bounds.x0, p.bounds.y0]);
        let begin = |encoder: &mut wgpu::CommandEncoder| {
            let mut pass = encoder
                .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("smudge"), timestamp_writes: None })
                .forget_lifetime();
            pass.set_bind_group(1, brush, &[]);
            pass
        };
        let mut pass = begin(encoder);
        for (k, piece) in pieces.iter().enumerate() {
            if let Some((_, out, into)) = overs.next_if(|o| o.0 == k) {
                drop(pass);
                hand_over(encoder, carry, &smudge.carries, out, into);
                pass = begin(encoder);
            }
            let offsets: Vec<u32> = piece
                .uniforms
                .iter()
                .map(|u| {
                    let mut run = u.run;
                    run[2] = step - 1;
                    params.push(&SmudgeUniform {
                        origin,
                        target_origin,
                        stride,
                        rows: reach.height(),
                        paper,
                        run,
                        ..*u
                    })
                })
                .collect();
            for &(pipe, which, [mut x, mut y]) in &piece.dispatches {
                let Some((&offset, u)) = offsets.get(which).zip(piece.uniforms.get(which)) else { continue };
                pass.set_bind_group(0, &bind, &[offset, piece.listed]);
                if matches!(pipe, Pipe::WetPlots)
                    && u.plot <= 32
                    && u.count >= 16
                    && let Some(p) = pipelines
                {
                    let span = |shift: u32| {
                        let from = (u.part >> shift) & 255u32;
                        let end = ((u.part >> (shift + 16)) & 255u32).min(u.plot);
                        end.saturating_sub(from).div_ceil(2)
                    };
                    pass.set_pipeline(&p.pickup);
                    pass.dispatch_workgroups(span(0), span(8), 1);
                    self.dispatched.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    continue;
                }
                if let Some((bins, p)) = stamp_tiles.zip(pipelines.and_then(|p| p.tiled.as_ref())) {
                    pass.set_bind_group(2, bins, &[]);
                    if u.count > 0 {
                        let blocks = u.count.div_ceil(16);
                        for (pipe, width, depth) in [(&p.pickup, 2, blocks), (&p.carries, 8, 1), (&p.plots, 8, blocks)]
                        {
                            pass.set_pipeline(pipe);
                            pass.dispatch_workgroups(u.plot.div_ceil(width), u.plot.div_ceil(width), depth);
                        }
                        self.dispatched.fetch_add(3, std::sync::atomic::Ordering::Relaxed);
                    }
                    pass.set_pipeline(&p.deposit);
                } else {
                    pass.set_pipeline(match pipe {
                        Pipe::Carry => &compute.smudge_carry,
                        Pipe::Dull => &compute.smudge_dull,
                        Pipe::BlurDown => &compute.smudge_blur_down,
                        Pipe::BlurAcross => &compute.smudge_blur_across,
                        Pipe::Deposit => pipelines.map_or(&compute.smudge_deposit, |p| &p.deposit),
                        Pipe::DepositRun => pipelines.map_or(&compute.smudge_deposit_run, |p| &p.deposit_run),
                        Pipe::Synthesize => pipelines.map_or(&compute.smudge_synthesize, |p| &p.synthesize),
                        Pipe::WetPlots => pipelines.map_or(&compute.smudge_wet_plots, |p| &p.plots),
                    });
                }
                if step == 2
                    && stamp_tiles.is_none()
                    && matches!(pipe, Pipe::Deposit | Pipe::DepositRun | Pipe::Synthesize)
                {
                    let [a, b, c, d] = u.bbox;
                    let grid = sampled_rect(IRect::new(a, b, c, d), step);
                    x = grid.width().div_ceil(8);
                    y = grid.height().div_ceil(8);
                }
                if x != 0 && y != 0 {
                    pass.dispatch_workgroups(x, y, 1);
                }
                self.dispatched.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // On OpenGL the window's passes end with a dispatch over no pixels, so that the copy back
        // below has all the last one wrote. Behind the barrier wgpu puts before a copy from a buffer
        // a shader wrote (`GL_PIXEL_BUFFER_BARRIER_BIT`), an Adreno 750's OpenGL ES copied the
        // window back without some of the last dispatch's writes: a few columns at a stamp's edge,
        // at times a workgroup's pixels, not the same from one time to the next (a Legion, 2026-11;
        // seen with a brush image that isn't clear at the quad's edges). A stamp's dispatch with
        // another after it, behind the storage barrier between them, always came out whole, and so
        // does the last one with this after it (its box empty: it lays nothing). It costs a
        // dispatch of one workgroup a window.
        if self.wet_settle
            && !resident_textures
            && let Some((piece, head)) = pieces.last().and_then(|p| p.uniforms.first().map(|u| (p, u)))
        {
            let none =
                params.push(&SmudgeUniform { origin, stride, rows: reach.height(), paper, bbox: [0; 4], ..*head });
            pass.set_bind_group(0, &bind, &[none, piece.listed]);
            pass.set_pipeline(pipelines.map_or(&compute.smudge_deposit, |p| &p.deposit));
            pass.dispatch_workgroups(1, 1, 1);
        }
        drop(pass);
        if let Some(smudge) = self.smudge.as_mut() {
            smudge.resident = resident;
        }
        if resident_textures {
            if work {
                self.dirty = self.dirty.union(writes);
            }
        } else {
            self.window_out(gpu, encoder, reach, writes, (work, kept));
        }
        true
    }

    /// Keeps the paint near its stroke when a whole canvas does not fit the resident budget.
    /// A growing region carries its tiles over intact. If it outgrows the budget, the windowed
    /// renderer can still use those same tiles at their existing texture offsets.
    fn reserve_wet_region(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, reach: IRect) -> bool {
        let full = self.full();
        let low_memory = self.low_memory();
        let room = if self.resident_budget == 0 { 128 << 20 } else { (self.resident_budget / 16).min(128 << 20) };
        let Some(smudge) = self.smudge.as_mut().filter(|s| s.may_reside_wet && !s.stalled) else { return false };
        let side = smudge.tile;
        let step = side as i32;
        let lower = |n: i32| n - n.rem_euclid(step);
        let upper = |n: i32| lower(n.saturating_sub(1)).saturating_add(step);
        let reached = IRect::new(lower(reach.x0), lower(reach.y0), upper(reach.x1), upper(reach.y1)).intersect(full);
        if smudge.wet_textures.as_ref().is_some_and(|wet| wet.bounds.intersect(reached) == reached) {
            return true;
        }
        let kept = smudge.tiles.keys().fold(IRect::EMPTY, |all, &at| all.union(tile_rect(at, side))).intersect(full);
        let need = reached.union(kept);
        let spare = IRect::new(need.x0 - step, need.y0 - step, need.x1 + step, need.y1 + step).intersect(full);
        let amount = smudge.keeps.amount;
        // Keep the usual allocation for short strokes. A long stroke can grow past
        // it if the device has room for the settled paint.
        let can_grow = !low_memory && !WetTextures::fits(need, amount, false);
        let next = [full, spare, need]
            .into_iter()
            .find(|&r| WetTextures::fits(r, amount, low_memory) || (can_grow && WetTextures::bytes(r, amount) <= room))
            .and_then(|r| WetTextures::new(gpu, r, side, amount));
        let previous = smudge.wet_textures.take();
        let Some(next) = next else {
            smudge.may_reside_wet = false;
            return false;
        };
        if let Some(previous) = previous {
            if !kept.is_empty() {
                previous.copy_into(gpu, encoder, &next, kept);
            }
            for (&at, tile) in &mut smudge.tiles {
                *tile = next.tile(tile_rect(at, side).intersect(full));
            }
        }
        smudge.wet_textures = Some(next);
        true
    }

    /// Snapshot each new tile before writing. A pass that only reads an untouched
    /// tile sees the current layer, as it does in a window.
    fn wet_textures_in(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        reach: IRect,
        writes: &[IRect],
    ) -> bool {
        self.keep_for_mark(gpu, encoder, writes);
        let full = self.full();
        let Some(smudge) = self.smudge.as_mut().filter(|s| !s.stalled) else { return false };
        let Some(wet) = smudge.wet_textures.as_ref() else { return false };
        let Some(layer) = self.layers.get(&smudge.into) else { return false };
        for at in tiles_of(reach, smudge.tile) {
            if smudge.tiles.contains_key(&at) {
                continue;
            }
            let tile = tile_rect(at, smudge.tile).intersect(full);
            let written = writes.iter().any(|w| !w.intersect(tile).is_empty());
            let rect = if written { tile } else { tile.intersect(reach) };
            let [x, y] = wet.origin_of(rect);
            let from = copy_at(&layer.texture, rect.x0, rect.y0);
            let size = extent(rect.width(), rect.height());
            gpu.copy_texture_to_texture(encoder, from, copy_at(wet.before.texture(), x, y), size);
            if written {
                gpu.copy_texture_to_texture(encoder, from, copy_at(wet.grained.texture(), x, y), size);
                smudge.tiles.insert(at, wet.tile(tile));
            }
        }
        smudge.laid = true;
        true
    }

    /// Makes room to put aside the carries of the copies of the stroke that `pieces` work in (and of
    /// the one whose carry the stroke's holds), where more than one copy is among them. A copy whose
    /// carry can't be put aside (past the GPU's memory) works in the carry as the others leave it.
    fn ready_asides(&mut self, gpu: &Gpu, pieces: &[Piece]) {
        let device = &gpu.device;
        let in_fragments = self.pipelines.compute.is_none();
        let Some(smudge) = self.smudge.as_mut() else { return };
        let mut copies: Vec<usize> = pieces.iter().filter(|p| p.carry_use().is_some()).map(|p| p.carry).collect();
        copies.extend(smudge.resident.map(|r| r.0));
        copies.sort_unstable();
        copies.dedup();
        if copies.len() < 2 {
            return;
        }
        let wet = smudge.wet;
        for copy in copies {
            let Some(carry) = smudge.carries.get_mut(copy) else { continue };
            if carry.aside.is_some() || carry.unkept {
                continue;
            }
            let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let aside = if in_fragments {
                let side = if wet { super::WET_PLOT_MOST } else { super::SMUDGE_GRID };
                super::Aside::Texture(super::fragments::Tex::new(
                    gpu,
                    "smudge carry aside",
                    side,
                    side,
                    super::fragments::CARRY_FORMAT,
                ))
            } else {
                super::Aside::Buffer(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("smudge carry aside"),
                    size: aside_bytes(wet),
                    usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }))
            };
            if let Some(why) = pollster::block_on(invalid.pop()).or(pollster::block_on(memory.pop())) {
                log::error!("smudging: a symmetry's copy's carry couldn't be put aside: {why}");
                carry.unkept = true;
                continue;
            }
            carry.aside = Some(aside);
        }
    }

    /// Room for `count` more smudge uniforms: when the buffer they go in is full, what it holds is
    /// written to it now (the passes laid with it read that) and the rest start a bigger one, as far
    /// as a buffer may be (see `Canvas::buffer_most`; past it, said once).
    pub(super) fn smudge_uniform_room(&mut self, gpu: &Gpu, params: &mut UniformData, count: usize) {
        let slots = SMUDGE_UNIFORM_SIZE.div_ceil(SLOT) * count as u64;
        if params.data.len() as u64 / SLOT + slots <= self.smudge_capacity {
            return;
        }
        if !params.data.is_empty() {
            gpu.queue.write_buffer(&self.smudge_params, 0, &params.data);
        }
        *params = UniformData::default();
        let most = self.slots_most(&gpu.device);
        if slots > most {
            self.tell_buffer_most(format_args!(
                "smudging: a window's {slots} uniform slots are past the {most} a buffer holds here"
            ));
        }
        self.smudge_capacity = self.smudge_capacity.max(slots).next_power_of_two().min(most);
        self.smudge_params = smudge_params(&gpu.device, self.smudge_capacity);
    }

    /// Readies the open smudge stroke's window over `reach`, its passes writing within `writes`: the
    /// buffers made big enough, the tiles they write to made (the layer as it was kept first), and
    /// all of it copied in (the layer as it was if they read it, `before`). False if what it takes
    /// couldn't be made: refused if the stroke has laid nothing yet, else it lays nothing more (and
    /// either way it is told).
    fn window_in(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        reach: IRect,
        writes: &[IRect],
        before: bool,
        copy_layer: bool,
    ) -> bool {
        let device = &gpu.device;
        // what the passes write, as it is before them, for the stroke's mark to go back to
        self.keep_for_mark(gpu, encoder, writes);
        let full = self.full();
        let also = self.smudge_also();
        let room = self.smudge_room;
        let Some(smudge) = self.smudge.as_mut() else { return false };
        let Some(layer) = self.layers.get(&smudge.into) else { return false };
        let also: Vec<&wgpu::Texture> = also.iter().filter_map(|id| self.layers.get(id)).map(|l| &l.texture).collect();
        if smudge.stalled {
            return false;
        }
        let (keeps, side) = (smudge.keeps, smudge.tile);
        let (width, height) = (reach.width(), reach.height());
        let row = row_bytes(width);
        let bytes = u64::from(row) * u64::from(height);
        let small = smudge
            .window
            .as_ref()
            .is_none_or(|w| w.bytes < bytes || w.before.width() < width || w.before.height() < height);
        let mut missing: Vec<(u32, u32)> =
            writes.iter().flat_map(|w| tiles_of(*w, side)).filter(|t| !smudge.tiles.contains_key(t)).collect();
        missing.sort_unstable();
        missing.dedup();
        if small || !missing.is_empty() {
            let allocates = small || missing.iter().any(|at| !smudge.redraw_tiles.contains_key(at));
            let scopes = allocates.then(|| {
                let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
                (invalid, memory)
            });
            let window = small.then(|| {
                // grown in steps, so a stroke that reaches further doesn't make them every frame
                let most = room / keeps.halves();
                let bytes = bytes.next_multiple_of(1 << 20).min(most).max(bytes);
                let side = |n: u32, of: u32| n.next_multiple_of(256).min(of).max(n);
                let before =
                    texture(gpu, "smudge window", side(width, self.width), side(height, self.height), LAYER_FORMAT);
                Window {
                    work: window_buffer(device, "smudge layer", bytes),
                    grained: keeps.grained.then(|| window_buffer(device, "smudge grained", bytes)),
                    amount: (keeps.amount || keeps.shown)
                        .then(|| window_buffer(device, "smudge amount", bytes * keeps.halves())),
                    before_view: before.create_view(&wgpu::TextureViewDescriptor::default()),
                    before,
                    bytes,
                }
            });
            let tile = |label| texture(gpu, label, side, side, LAYER_FORMAT);
            let made: Vec<_> = missing
                .into_iter()
                .map(|at| {
                    if let Some(tile) = smudge.redraw_tiles.remove(&at) {
                        return (at, tile, true);
                    }
                    let tile = Tile {
                        origin: [0, 0],
                        before: tile("smudge before"),
                        grained: keeps.grained.then(|| tile("smudge grained")),
                        amount: keeps.amount.then(|| tile("smudge amount")),
                        shown: keeps.shown.then(|| tile("smudge shown")),
                        more: also.iter().map(|_| tile("smudge kept")).collect(),
                    };
                    (at, tile, false)
                })
                .collect();
            let failed = scopes.and_then(|(invalid, memory)| {
                let invalid = pollster::block_on(invalid.pop());
                let memory = pollster::block_on(memory.pop());
                invalid.or(memory)
            });
            if let Some(e) = failed {
                log::error!("smudging: {e}");
                self.smudge_untold = true;
                if smudge.laid {
                    smudge.stalled = true;
                } else {
                    self.smudge = None;
                    self.smudge_refused = true;
                }
                return false;
            }
            if let Some(window) = window {
                smudge.window = Some(window);
            }
            for (at, tile, reused) in made {
                // the layer there as it was: the stroke hasn't written to it yet
                let r = tile_rect(at, side).intersect(full);
                for into in core::iter::once(&tile.before).filter(|_| !reused).chain(&tile.grained) {
                    gpu.copy_texture_to_texture(
                        encoder,
                        copy_at(&layer.texture, r.x0, r.y0),
                        copy_at(into, 0, 0),
                        extent(r.width(), r.height()),
                    );
                }
                if reused {
                    for texture in tile.amount.iter().chain(&tile.shown) {
                        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                        drop(super::render_pass(
                            encoder,
                            "reset wet tile",
                            &view,
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        ));
                    }
                } else {
                    for (from, into) in also.iter().zip(&tile.more) {
                        gpu.copy_texture_to_texture(
                            encoder,
                            copy_at(from, r.x0, r.y0),
                            copy_at(into, 0, 0),
                            extent(r.width(), r.height()),
                        );
                    }
                }
                smudge.tiles.insert(at, tile);
            }
        }
        smudge.laid = true;
        let Some(window) = smudge.window.as_ref() else { return false };
        let size = extent(width, height);
        // the layer as the stroke has left it, and as it was where the stroke hasn't been
        let from_layer = copy_at(&layer.texture, reach.x0, reach.y0);
        if copy_layer {
            gpu.copy_texture_to_buffer(encoder, from_layer, in_buffer(&window.work, 0, row, height), size);
        }
        // the stroke's tiles under the window: each one's part of it (in the window), and where
        // that starts in the tile
        let parts: Vec<(&Tile, IRect, (i32, i32))> = tiles_of(reach, side)
            .filter_map(|at| {
                let tile = smudge.tiles.get(&at)?;
                let t = tile_rect(at, side);
                let r = t.intersect(reach);
                (!r.is_empty()).then_some((tile, r, (r.x0 - t.x0 + tile.origin[0], r.y0 - t.y0 + tile.origin[1])))
            })
            .collect();
        // what the stroke keeps where it has been, a kind at a time: put together in the window's
        // texture first (the layer, or nothing, with each tile's part over it), then copied into
        // its buffer whole rows at a time. A copy from a texture into the middle of a buffer's rows
        // can write over the rest of them, as Direct3D 12 without unrestricted copy pitches does
        // (see `crate::placed`), and as a driver that writes a copy's rows whole would: tiles'
        // parts copied straight in wrote over their neighbours' (on some phones, blocks of a
        // tile's size came out in solid colour, #357). The texture ends up holding the layer as it
        // was, as the passes read it.
        let at_window = |r: IRect| copy_at(&window.before, r.x0 - reach.x0, r.y0 - reach.y0);
        let area = |r: IRect| u64::from(r.width()) * u64::from(r.height());
        let whole = u64::from(width) * u64::from(height);
        let coverage = window.amount.as_ref();
        let kinds: [(Option<&wgpu::Buffer>, u64, KeptOf, bool); 3] = [
            (window.grained.as_ref(), 0, |t| t.grained.as_ref(), true),
            (coverage.filter(|_| keeps.amount), 0, |t| t.amount.as_ref(), false),
            (coverage.filter(|_| keeps.shown), bytes, |t| t.shown.as_ref(), false),
        ];
        for (buffer, start, kept, from_the_layer) in kinds {
            let Some(buffer) = buffer else { continue };
            let theirs: Vec<(&wgpu::Texture, IRect, (i32, i32))> =
                parts.iter().filter_map(|&(tile, r, at)| Some((kept(tile)?, r, at))).collect();
            if theirs.is_empty() {
                if from_the_layer {
                    gpu.copy_texture_to_buffer(encoder, from_layer, in_buffer(buffer, start, row, height), size);
                } else {
                    encoder.clear_buffer(buffer, start, Some(bytes));
                }
                continue;
            }
            if let &[(texture, r, (x, y))] = theirs.as_slice()
                && r == reach
            {
                gpu.copy_texture_to_buffer(
                    encoder,
                    copy_at(texture, x, y),
                    in_buffer(buffer, start, row, height),
                    size,
                );
                continue;
            }
            // (under what the tiles' parts don't cover)
            if theirs.iter().map(|t| area(t.1)).sum::<u64>() < whole {
                if from_the_layer {
                    gpu.copy_texture_to_texture(encoder, from_layer, copy_at(&window.before, 0, 0), size);
                } else {
                    drop(super::render_pass(
                        encoder,
                        "smudge window cleared",
                        &window.before_view,
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    ));
                }
            }
            for (kept, r, (x, y)) in theirs {
                gpu.copy_texture_to_texture(encoder, copy_at(kept, x, y), at_window(r), extent(r.width(), r.height()));
            }
            gpu.copy_texture_to_buffer(
                encoder,
                copy_at(&window.before, 0, 0),
                in_buffer(buffer, start, row, height),
                size,
            );
        }
        if before {
            if parts.iter().map(|p| area(p.1)).sum::<u64>() < whole {
                gpu.copy_texture_to_texture(encoder, from_layer, copy_at(&window.before, 0, 0), size);
            }
            for &(tile, r, (x, y)) in &parts {
                gpu.copy_texture_to_texture(
                    encoder,
                    copy_at(&tile.before, x, y),
                    at_window(r),
                    extent(r.width(), r.height()),
                );
            }
        }
        true
    }

    /// Puts what the passes in the window over `reach` changed within `changed` back: into the
    /// layer if they changed it (`work`), and into the stroke's tiles if they changed what it
    /// keeps (`kept`).
    fn window_out(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        reach: IRect,
        changed: IRect,
        (work, kept): (bool, bool),
    ) {
        if changed.is_empty() {
            return;
        }
        let Some(smudge) = self.smudge.as_ref() else { return };
        let (Some(window), Some(layer)) = (smudge.window.as_ref(), self.layers.get(&smudge.into)) else { return };
        let row = row_bytes(reach.width());
        let bytes = u64::from(row) * u64::from(reach.height());
        let offset = |r: IRect| in_window(reach, r);
        if work {
            gpu.copy_buffer_to_texture(
                encoder,
                in_buffer(&window.work, offset(changed), row, changed.height()),
                copy_at(&layer.texture, changed.x0, changed.y0),
                extent(changed.width(), changed.height()),
            );
            self.dirty = self.dirty.union(changed);
        }
        if !kept {
            return;
        }
        for at in tiles_of(changed, smudge.tile) {
            let Some(tile) = smudge.tiles.get(&at) else { continue };
            let t = tile_rect(at, smudge.tile);
            let r = t.intersect(changed);
            if r.is_empty() {
                continue;
            }
            let x = r.x0 - t.x0 + tile.origin[0];
            let y = r.y0 - t.y0 + tile.origin[1];
            let size = extent(r.width(), r.height());
            let halves = [
                (&tile.grained, &window.grained, 0),
                (&tile.amount, &window.amount, 0),
                (&tile.shown, &window.amount, bytes),
            ];
            for (kept, buffer, start) in halves {
                if let (Some(kept), Some(buffer)) = (kept, buffer) {
                    gpu.copy_buffer_to_texture(
                        encoder,
                        in_buffer(buffer, start + offset(r), row, r.height()),
                        copy_at(kept, x, y),
                        size,
                    );
                }
            }
        }
    }

    /// Puts the open smudge stroke's layer back as it was wherever the stroke has written (and what
    /// it changes besides, as they were).
    pub(super) fn smudge_put_back(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) -> IRect {
        let full = self.full();
        let also = self.smudge_also();
        let Some(smudge) = self.smudge.as_ref() else { return IRect::EMPTY };
        let Some(layer) = self.layers.get(&smudge.into) else { return IRect::EMPTY };
        let also: Vec<Option<&wgpu::Texture>> = also.iter().map(|id| self.layers.get(id).map(|l| &l.texture)).collect();
        let mut restored = IRect::EMPTY;
        for (&at, tile) in &smudge.tiles {
            let r = tile_rect(at, smudge.tile).intersect(full);
            restored = restored.union(r);
            let back =
                std::iter::once((&tile.before, Some(&layer.texture))).chain(tile.more.iter().zip(also.iter().copied()));
            for (kept, to) in back {
                let Some(to) = to else { continue };
                gpu.copy_texture_to_texture(
                    encoder,
                    copy_at(kept, tile.origin[0], tile.origin[1]),
                    copy_at(to, r.x0, r.y0),
                    extent(r.width(), r.height()),
                );
            }
        }
        restored
    }

    /// The open smudge stroke's layer as it was over `rect` (within the canvas), into `into`.
    pub(super) fn smudge_before(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        rect: IRect,
        into: &wgpu::Texture,
    ) {
        self.smudge_before_of(gpu, encoder, rect, into, None);
    }

    /// What the open smudge stroke works in as it was over `rect` (within the canvas), into `into`;
    /// or (`also`) the one of the textures it changes besides (see [`Canvas::smudge_also`]).
    pub(super) fn smudge_before_of(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        rect: IRect,
        into: &wgpu::Texture,
        also: Option<usize>,
    ) {
        let Some(smudge) = self.smudge.as_ref() else { return };
        let id = match also {
            Some(k) => self.smudge_also().get(k).copied(),
            None => Some(smudge.into),
        };
        let Some(layer) = id.and_then(|id| self.layers.get(&id)) else { return };
        for at in tiles_of(rect, smudge.tile) {
            let t = tile_rect(at, smudge.tile);
            let r = t.intersect(rect);
            let from = smudge.tiles.get(&at).and_then(|tile| {
                let kept = match also {
                    Some(k) => tile.more.get(k)?,
                    None => &tile.before,
                };
                Some(copy_at(kept, r.x0 - t.x0 + tile.origin[0], r.y0 - t.y0 + tile.origin[1]))
            });
            gpu.copy_texture_to_texture(
                encoder,
                from.unwrap_or_else(|| copy_at(&layer.texture, r.x0, r.y0)),
                copy_at(into, r.x0 - rect.x0, r.y0 - rect.y0),
                extent(r.width(), r.height()),
            );
        }
    }

    /// The textures the open smudge stroke changes besides the one it works in: laying paint into
    /// its layer's store, the layer itself and the store's height.
    pub(super) fn smudge_also(&self) -> Vec<procraft_engine::document::LayerId> {
        let Some(smudge) = self.smudge.as_ref() else { return Vec::new() };
        smudge.store.as_ref().map_or_else(Vec::new, |s| vec![smudge.layer, s.planes[1]])
    }

    /// Makes the open smudge stroke's tiles under `rects` that it hasn't made yet (keeping what is
    /// under them as it was), before it writes there other than through a window; false if they
    /// couldn't be made (the stroke then lays nothing more).
    pub(super) fn smudge_keep(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, rects: &[IRect]) -> bool {
        let device = &gpu.device;
        let full = self.full();
        let also = self.smudge_also();
        let in_fragments = self.pipelines.compute.is_none();
        let Some(smudge) = self.smudge.as_mut() else { return false };
        if smudge.stalled {
            return false;
        }
        let Some(layer) = self.layers.get(&smudge.into) else { return false };
        let also: Vec<&wgpu::Texture> = also.iter().filter_map(|id| self.layers.get(id)).map(|l| &l.texture).collect();
        let (keeps, side) = (smudge.keeps, smudge.tile);
        let mut missing: Vec<(u32, u32)> = rects
            .iter()
            .flat_map(|w| tiles_of(w.intersect(full), side))
            .filter(|t| !smudge.tiles.contains_key(t))
            .collect();
        missing.sort_unstable();
        missing.dedup();
        if missing.is_empty() {
            return true;
        }
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let tile = |label| texture(gpu, label, side, side, LAYER_FORMAT);
        // (the amounts' bits as words in fragment passes, as their bytes elsewhere)
        let amounts = if in_fragments { super::fragments::AMOUNT_FORMAT } else { LAYER_FORMAT };
        let amount_tile = |label| texture(gpu, label, side, side, amounts);
        let made: Vec<((u32, u32), Tile)> = missing
            .iter()
            .map(|&at| {
                let tile = Tile {
                    origin: [0, 0],
                    before: tile("smudge before"),
                    grained: keeps.grained.then(|| tile("smudge grained")),
                    amount: keeps.amount.then(|| amount_tile("smudge amount")),
                    shown: keeps.shown.then(|| amount_tile("smudge shown")),
                    more: also.iter().map(|_| tile("smudge kept")).collect(),
                };
                (at, tile)
            })
            .collect();
        if let Some(e) = pollster::block_on(invalid.pop()).or(pollster::block_on(memory.pop())) {
            log::error!("smudging: {e}");
            self.smudge_untold = true;
            smudge.stalled = true;
            return false;
        }
        smudge.laid = true;
        for (at, tile) in made {
            let r = tile_rect(at, side).intersect(full);
            let from = std::iter::once((&layer.texture, &tile.before))
                .chain(tile.grained.iter().map(|g| (&layer.texture, g)))
                .chain(also.iter().copied().zip(&tile.more));
            for (from, into) in from {
                gpu.copy_texture_to_texture(
                    encoder,
                    copy_at(from, r.x0, r.y0),
                    copy_at(into, 0, 0),
                    extent(r.width(), r.height()),
                );
            }
            smudge.tiles.insert(at, tile);
        }
        true
    }
}

/// Bytes a copy's carry takes put aside: wet paint's carried-over plot, or a smudge's grid.
fn aside_bytes(wet: bool) -> u64 {
    let side = if wet { super::WET_PLOT_MOST } else { super::SMUDGE_GRID };
    u64::from(side * side) * 16
}

/// Where what is kept of a copy's carry lies (see [`Kept`]): bytes into the stroke's carry buffer
/// and into the copy's put aside, and how many; none for nothing.
fn kept_bytes(kept: Kept) -> Option<(u64, u64, u64)> {
    match kept {
        Kept::Nothing => None,
        // the grid's rows within that many cells of its middle
        Kept::Cells(cells) => {
            let cells = cells.clamp(0, super::SMUDGE_REACH);
            let row = u64::from(super::SMUDGE_GRID) * 16;
            let at = u64::from((super::SMUDGE_GRID as i32 / 2 - cells).unsigned_abs()) * row;
            Some((at, at, (2 * cells.unsigned_abs() as u64 + 1) * row))
        }
        Kept::Plot { which, texels } => {
            let carried = u64::from(super::WET_PLOT_MOST * super::WET_PLOT_MOST);
            Some((u64::from(which.min(1)) * carried * 16, 0, u64::from(texels).min(carried) * 16))
        }
    }
}

/// Hands the stroke's carry buffer `carry` from copy `out` (what of its carry is kept goes aside) to
/// copy `into` (what of its carry its piece reads comes back).
fn hand_over(
    encoder: &mut wgpu::CommandEncoder,
    carry: &wgpu::Buffer,
    carries: &[super::Carry],
    out: Option<(usize, Kept)>,
    (into, needs): (usize, Kept),
) {
    let aside = |copy: usize| match carries.get(copy).and_then(|c| c.aside.as_ref()) {
        Some(super::Aside::Buffer(buffer)) => Some(buffer),
        _ => None,
    };
    if let Some((copy, kept)) = out
        && let (Some(aside), Some((at, aside_at, bytes))) = (aside(copy), kept_bytes(kept))
    {
        encoder.copy_buffer_to_buffer(carry, at, aside, aside_at, bytes);
    }
    if let (Some(aside), Some((at, aside_at, bytes))) = (aside(into), kept_bytes(needs)) {
        encoder.copy_buffer_to_buffer(aside, aside_at, carry, at, bytes);
    }
}

/// A smudge stroke's tiles, by where they are.
pub(super) type Tiles = BTreeMap<(u32, u32), Tile>;

impl super::Smudge {
    /// The textures the stroke holds: its tiles' and its window's (and in fragment passes, what
    /// the brush carries, and what its copies' carries are put aside in).
    pub(super) fn textures(&self) -> Vec<&wgpu::Texture> {
        let tiles = self.tiles.values().chain(self.redraw_tiles.values()).flat_map(|t| {
            std::iter::once(&t.before)
                .chain(t.grained.iter())
                .chain(t.amount.iter())
                .chain(t.shown.iter())
                .chain(t.more.iter())
        });
        let asides = self.carries.iter().filter_map(|c| match &c.aside {
            Some(super::Aside::Texture(tex)) => Some(&tex.texture),
            _ => None,
        });
        let fragments = self
            .held
            .iter()
            .flat_map(|h| h.textures())
            .chain(self.frag_window.iter().flat_map(|w| w.textures()))
            .chain(asides);
        tiles
            .chain(self.window.as_ref().map(|w| &w.before))
            .chain(self.wet_textures.iter().flat_map(WetTextures::textures))
            .chain(self.passed.as_ref().map(|p| &p.0))
            .chain(fragments)
            .chain(self.rewind.iter().flat_map(super::rewind::Rewind::textures))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_the_longest_that_fits_and_never_none() {
        assert_eq!(runs(0, 10, |a, b| b - a <= 4), [(0, 4), (4, 8), (8, 10)]);
        assert_eq!(runs(3, 5, |_, _| false), [(3, 4), (4, 5)]);
        assert_eq!(runs(0, 7, |_, _| true), [(0, 7)]);
        assert!(runs(4, 4, |_, _| true).is_empty());
    }

    #[test]
    fn a_reach_is_held_to_the_canvas_as_the_shader_holds_its_reads() {
        let full = IRect::from_size(100, 50);
        // bilinear around 10..20, a pixel to spare
        assert_eq!(read_reach(Vec2::new(10.0, 10.0), Vec2::new(20.0, 12.0), full), IRect::new(8, 8, 22, 14));
        // wholly off the canvas: the edge pixels the shader clamps to
        assert_eq!(read_reach(Vec2::new(-40.0, 70.0), Vec2::new(-30.0, 80.0), full), IRect::new(0, 49, 1, 50));
        assert_eq!(read_reach(Vec2::new(f32::NAN, 0.0), Vec2::new(1.0, 1.0), full), full);
        // the tiles a rect touches
        let t = TILE as i32;
        let tiles: Vec<_> = tiles_of(IRect::new(t - 6, 10, t + 4, 2 * t + 88), TILE).collect();
        assert_eq!(tiles, [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)]);
        assert_eq!(tiles_of(IRect::EMPTY, TILE).count(), 0);
        // a thin brush's, half as wide
        let thin: Vec<_> = tiles_of(IRect::new(t - 6, 10, t + 4, 300), THIN_TILE).collect();
        assert_eq!(thin, [(1, 0), (2, 0), (1, 1), (2, 1)]);
        assert_eq!(tile_rect((2, 1), THIN_TILE), IRect::new(512, 256, 768, 512));
        assert_eq!((tile_for(Some(20.0), false), tile_for(Some(600.0), false)), (THIN_TILE, TILE));
        assert_eq!((tile_for(None, false), tile_for(Some(20.0), true)), (TILE, TILE));
        assert_eq!(part(0, 0, 255, 255), WHOLE);
    }

    #[test]
    fn each_tile_s_part_of_a_window_starts_where_a_copy_can_place_it() {
        // windows from any column, wide and narrow, over tiles they cross part of
        let windows = [(0, 0, 1, 1), (3, 7, 900, 300), (250, 250, 20, 700), (257, 1, 1500, 2), (1023, 511, 513, 257)];
        for (x0, y0, w, h) in windows.into_iter().chain([(130, 129, 4000, 9), (5000, 3, 77, 600)]) {
            let reach = window_reach(IRect::new(x0, y0, x0 + w, y0 + h));
            assert!(reach.x0 <= x0 && x0 - reach.x0 < 128, "{reach:?}");
            assert_eq!((reach.x1, reach.y0, reach.y1), (x0 + w, y0, y0 + h));
            let bytes = u64::from(row_bytes(reach.width())) * u64::from(reach.height());
            for at in tiles_of(reach, TILE) {
                let r = tile_rect(at, TILE).intersect(reach);
                // the amount's second half too
                for start in [0, bytes] {
                    assert_eq!((start + in_window(reach, r)) % u64::from(PLACEMENT), 0, "{reach:?} {at:?}");
                }
            }
        }
        assert_eq!(window_reach(IRect::EMPTY), IRect::EMPTY);
    }
}
