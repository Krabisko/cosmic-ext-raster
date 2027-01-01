//! The wallpaper on the desktop: one window per monitor on the background layer, and a second one
//! below it for the lock screen. COSMIC hides the upper one while the screen is locked.

use crate::gpu::{Gpu, instance};
use crate::painter::{Data, Painter, Size, for_lock_screen};
use crate::worker::{self, News};
use raster_common::Config;
use cosmic_protocols::session_lock_layer::v1::client::cosmic_session_lock_layer_manager_v1::CosmicSessionLockLayerManagerV1;
use calloop::{EventLoop, channel};
use calloop_wayland_source::WaylandSource;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure, SurfaceKind},
    },
};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    WEnum,
    globals::registry_queue_init,
    protocol::{wl_output::{Transform, WlOutput}, wl_pointer::WlPointer, wl_seat::{self, WlSeat}, wl_surface::WlSurface},
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::{ext_image_capture_source_v1::ExtImageCaptureSourceV1, ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1},
    image_copy_capture::v1::client::{ext_image_copy_capture_cursor_session_v1::{self, ExtImageCopyCaptureCursorSessionV1}, ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1},
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::{self, WpFractionalScaleV1}},
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

/// `cosmic-bg` needs a moment to place its own window; the newest one is on top.
const LET_OTHERS_START: Duration = Duration::from_secs(2);

struct Window {
    // Dropped in this order: the picture must go before the window it is on.
    screen: Option<wgpu::Surface<'static>>,
    viewport: Option<WpViewport>,
    scaling: Option<WpFractionalScaleV1>,
    layer: LayerSurface,
    output: WlOutput,
    /// For the lock screen.
    lock: bool,
    logical: (u32, u32),
    scale: f64,
    /// Real pixels of the monitor, if known: more exact than `scale`, which COSMIC rounds up to 1.
    real: Option<(u32, u32)>,
    /// Size `screen` is set up for.
    ready_for: (u32, u32),
    /// When a picture was sent that the desktop has not shown yet. Covered windows stay like this.
    waiting: Option<Instant>,
    /// Which picture is shown.
    shown: Option<(Size, u64)>,
    /// For which sheet this was made.
    group: Option<(u64, wgpu::BindGroup)>,
    format: Option<wgpu::TextureFormat>,
    /// Size on the desktop that was announced last.
    placed: (u32, u32),
    /// The desktop owes an answer; asking again each time would pile up requests behind covered windows.
    asked: bool,
}

impl Window {
    fn pixels(&self) -> (u32, u32) {
        if let Some(real) = self.real.filter(|_| self.viewport.is_some()) {
            return real;
        }
        let part = |v: u32| ((v as f64 * self.scale).round() as u32).max(1);
        (part(self.logical.0), part(self.logical.1))
    }

    fn size(&self) -> Size {
        let (w, h) = self.pixels();
        Size { width: w, height: h, logical_height: self.logical.1 }
    }

    /// Can take a new picture. The waiting time ends anyway after a while, in case an answer got lost.
    fn free(&self) -> bool {
        self.logical.0 > 0 && self.waiting.is_none_or(|at| at.elapsed() > Duration::from_secs(10))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.screen = None;
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        if let Some(s) = self.scaling.take() {
            s.destroy();
        }
    }
}

struct Picture {
    painter: Painter,
    /// Counts drawn pictures.
    drawn: u64,
}

/// Follows the cursor on one monitor. The desktop icons lie above the wallpaper and take all pointer
/// events, so the compositor is asked where the cursor is, as screen recorders do. No picture is taken.
struct Watch {
    output: WlOutput,
    source: ExtImageCaptureSourceV1,
    session: ExtImageCopyCaptureCursorSessionV1,
    /// In pixels of the monitor's mode; none while the cursor is elsewhere.
    at: Option<(i32, i32)>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.session.destroy();
        self.source.destroy();
    }
}

/// A place in the mode's pixels, as 0..1 of the screen the way it stands.
fn upright(u: f32, v: f32, transform: Transform) -> [f32; 2] {
    match transform {
        Transform::_90 => [v, 1.0 - u],
        Transform::_180 => [1.0 - u, 1.0 - v],
        Transform::_270 => [1.0 - v, u],
        Transform::Flipped => [1.0 - u, v],
        Transform::Flipped90 => [v, u],
        Transform::Flipped180 => [u, 1.0 - v],
        Transform::Flipped270 => [1.0 - v, 1.0 - u],
        _ => [u, v],
    }
}

/// Which picture a window shows: size, lock screen, and the monitor if it has its own cursor.
type Key = (Size, bool, Option<u32>);

struct App {
    handle: QueueHandle<App>,
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    viewporter: Option<WpViewporter>,
    scaler: Option<WpFractionalScaleManagerV1>,
    /// Only on COSMIC, since version 1.12 or a little earlier.
    lock_layers: Option<CosmicSessionLockLayerManagerV1>,
    windows: Vec<Window>,
    /// Old windows, kept until the new ones show something, so nothing flashes.
    retired: Vec<Window>,
    retired_at: Instant,
    rebuild_at: Option<Instant>,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    /// One per colour format; monitors may differ.
    show: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    pictures: HashMap<Key, Picture>,
    pointer: Option<WlPointer>,
    /// Both only where the cursor can be followed.
    sources: Option<ExtOutputImageCaptureSourceManagerV1>,
    captures: Option<ExtImageCopyCaptureManagerV1>,
    watches: Vec<Watch>,
    config: Config,
    data: Arc<Data>,
    /// Time of the animation; stops while motion is paused.
    t: f64,
    last: Instant,
    failed: Option<String>,
    /// Last, so that it is dropped last: the graphics driver still uses it while windows close.
    connection: Connection,
}

pub fn run() -> Result<(), String> {
    let connection = Connection::connect_to_env().map_err(|e| format!("no Wayland desktop: {e}"))?;
    let (globals, queue) = registry_queue_init::<App>(&connection).map_err(|e| e.to_string())?;
    let handle = queue.handle();
    let layers = LayerShell::bind(&globals, &handle).map_err(|_| "this desktop has no wlr-layer-shell, which a wallpaper needs")?;
    // Only to learn whether there is a pointer; the wallpaper itself never gets its events.
    let _seat: Option<WlSeat> = globals.bind(&handle, 1..=5, ()).ok();
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &handle),
        compositor: CompositorState::bind(&globals, &handle).map_err(|e| e.to_string())?,
        layers,
        viewporter: globals.bind(&handle, 1..=1, ()).ok(),
        scaler: globals.bind(&handle, 1..=1, ()).ok(),
        lock_layers: globals.bind(&handle, 1..=1, ()).ok(),
        windows: vec![],
        retired: vec![],
        retired_at: Instant::now(),
        rebuild_at: Some(Instant::now() + LET_OTHERS_START),
        instance: instance(),
        gpu: None,
        show: HashMap::new(),
        pictures: HashMap::new(),
        pointer: None,
        sources: globals.bind(&handle, 1..=1, ()).ok(),
        captures: globals.bind(&handle, 1..=1, ()).ok(),
        watches: vec![],
        config: Config::load().unwrap_or_default(),
        data: Arc::default(),
        t: 0.0,
        last: Instant::now(),
        failed: None,
        connection: connection.clone(),
        handle,
    };
    if app.viewporter.is_none() {
        app.scaler = None; // useless without it
    }
    let mut events: EventLoop<App> = EventLoop::try_new().map_err(|e| e.to_string())?;
    WaylandSource::new(connection, queue).insert(events.handle()).map_err(|e| e.to_string())?;
    let (sender, receiver) = channel::channel();
    events
        .handle()
        .insert_source(receiver, |event, _, app| match event {
            channel::Event::Msg(news) => app.news(news),
            // Ending lets systemd start everything afresh, instead of showing old numbers for ever.
            channel::Event::Closed => app.failed = Some("the thread that collects the data has crashed".into()),
        })
        .map_err(|e| e.to_string())?;
    worker::start(move |news| sender.send(news).is_ok());

    let mut next = Instant::now();
    loop {
        let now = Instant::now();
        // With every window covered there is nothing to draw: sleep until the desktop asks again.
        let until = if app.windows.iter().any(Window::free) { next.saturating_duration_since(now) } else { Duration::from_secs(1) };
        events.dispatch(until.min(Duration::from_secs(1)), &mut app).map_err(|e| format!("desktop connection: {e}"))?;
        if let Some(error) = app.failed.take() {
            return Err(error);
        }
        if app.rebuild_at.is_some_and(|at| at <= Instant::now()) {
            app.rebuild();
        }
        let started = Instant::now();
        let changed = app.windows.iter().any(|w| w.free() && w.shown.is_none());
        if started >= next || changed {
            let fps = app.fps();
            app.frame(fps > 0)?;
            // Steady steps; start over after a delay.
            let step = Duration::from_secs_f64(if fps > 0 { 1.0 / fps as f64 } else { 1.0 });
            next = (next + step).max(started);
            if next > started + step {
                next = started + step;
            }
        }
    }
}

impl App {
    fn fps(&self) -> i64 {
        let fps = self.config.frame_rate(self.data.profile.as_deref(), self.data.game.as_ref().is_some_and(|g| g.running));
        // the usual rate is too low for the moment in which the digits change
        let changing = crate::clockface::progress(&self.config, &chrono::Local::now(), fps > 0).is_some();
        if changing { fps.max(60) } else { fps }
    }

    fn news(&mut self, news: News) {
        match news {
            News::Data(config, data) => {
                if config.on.lock_screen != self.config.on.lock_screen {
                    self.rebuild_at = Some(Instant::now());
                }
                (self.config, self.data) = (*config, data);
            }
            News::Covered => self.rebuild_at = Some(Instant::now() + LET_OTHERS_START),
        }
    }

    /// New windows for all monitors: the newest window of a layer is on top.
    fn rebuild(&mut self) {
        self.rebuild_at = None;
        self.retired.append(&mut self.windows);
        self.retired_at = Instant::now();
        for output in self.outputs.outputs().collect::<Vec<_>>() {
            if self.config.on.lock_screen && self.lock_layers.is_some() {
                self.add_window(output.clone(), true);
            }
            self.add_window(output, false);
        }
    }

    fn add_window(&mut self, output: WlOutput, lock: bool) {
        let surface = self.compositor.create_surface(&self.handle);
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.handle, ()));
        let scaling = self.scaler.as_ref().map(|s| s.get_fractional_scale(&surface, &self.handle, surface.clone()));
        // Clicks go to whatever is below.
        if let Ok(nothing) = Region::new(&self.compositor) {
            surface.set_input_region(Some(nothing.wl_region()));
        }
        let layer = self.layers.create_layer_surface(&self.handle, surface, Layer::Background, Some(raster_common::NAME), Some(&output));
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        if let (true, Some(manager), SurfaceKind::Wlr(surface)) = (lock, &self.lock_layers, layer.kind()) {
            manager.set_show_on_lock(surface);
        }
        layer.commit();
        let scale = self.outputs.info(&output).map_or(1.0, |i| i.scale_factor.max(1) as f64);
        self.windows.push(Window {
            screen: None,
            viewport,
            scaling,
            layer,
            output,
            lock,
            logical: (0, 0),
            scale,
            real: None,
            ready_for: (0, 0),
            waiting: None,
            shown: None,
            group: None,
            format: None,
            placed: (0, 0),
            asked: false,
        });
    }

    /// Pixels of a monitor as they lie on the desktop, when a window of this size fills it.
    fn real_pixels(&self, output: &WlOutput, logical: (u32, u32)) -> Option<(u32, u32)> {
        let info = self.outputs.info(output)?;
        let (w, h) = info.modes.iter().find(|m| m.current)?.dimensions;
        let turned = matches!(info.transform, Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270);
        let (w, h) = if turned { (h, w) } else { (w, h) };
        let fills = info.logical_size == Some((logical.0 as i32, logical.1 as i32));
        (fills && w > 0 && h > 0).then_some((w as u32, h as u32))
    }

    fn window(&mut self, surface: &WlSurface) -> Option<&mut Window> {
        self.windows.iter_mut().chain(&mut self.retired).find(|w| w.layer.wl_surface() == surface)
    }

    /// Follow the cursor on every monitor while that is wanted.
    fn watch_cursors(&mut self) {
        let (true, Some(pointer), Some(sources), Some(captures)) = (self.config.on.animate_cursor || self.config.on.animate_stars, &self.pointer, &self.sources, &self.captures) else {
            self.watches.clear();
            return;
        };
        for output in self.outputs.outputs() {
            if !self.watches.iter().any(|w| w.output == output) {
                let source = sources.create_source(&output, &self.handle, ());
                let session = captures.create_pointer_cursor_session(&source, pointer, &self.handle, output.clone());
                self.watches.push(Watch { output, source, session, at: None });
            }
        }
    }

    fn cursor(&self, output: &WlOutput) -> Option<[f32; 2]> {
        let (x, y) = self.watches.iter().find(|w| w.output == *output)?.at?;
        let info = self.outputs.info(output)?;
        let (w, h) = info.modes.iter().find(|m| m.current)?.dimensions;
        (w > 0 && h > 0).then(|| upright(x as f32 / w as f32, y as f32 / h as f32, info.transform))
    }

    fn key(&self, window: &Window) -> Key {
        let own = !window.lock && self.watches.iter().any(|w| w.output == window.output);
        (window.size(), window.lock, own.then(|| window.output.id().protocol_id()))
    }

    /// Draw what is due and show it on every monitor that can take it.
    fn frame(&mut self, moving: bool) -> Result<(), String> {
        let started = Instant::now();
        if moving {
            // after a pause the picture continues where it stopped
            self.t += (started - self.last).as_secs_f64().min(0.2);
        }
        self.last = started;
        self.watch_cursors();
        let mut wanted = HashMap::new();
        // Decided once: waiting times go on while drawing.
        let free: Vec<usize> = (0..self.windows.len()).filter(|i| self.windows[*i].free()).collect();
        for &i in &free {
            self.prepare(i)?;
            let window = &self.windows[i];
            wanted.insert(self.key(window), self.cursor(&window.output));
        }
        let keys: Vec<Key> = self.windows.iter().map(|w| self.key(w)).collect();
        let Some(gpu) = &self.gpu else { return Ok(()) };
        for (key, cursor) in wanted {
            let (size, lock) = (key.0, key.1);
            let picture = self.pictures.entry(key).or_insert_with(|| Picture { painter: Painter::new(size), drawn: 0 });
            picture.painter.cursor = cursor;
            let config = if lock { &for_lock_screen(&self.config) } else { &self.config };
            if picture.painter.draw(gpu, config, &self.data, chrono::Local::now(), self.t, moving)? {
                picture.drawn += 1;
            }
        }
        for i in free {
            let window = &mut self.windows[i];
            let size = window.size();
            let picture = &self.pictures[&keys[i]];
            if window.shown == Some((size, picture.drawn)) {
                continue;
            }
            let (Some(screen), Some(show)) = (&window.screen, window.format.and_then(|f| self.show.get(&f))) else { continue };
            let target = match screen.get_current_texture() {
                Ok(target) => target,
                Err(wgpu::SurfaceError::Timeout) => continue,
                Err(wgpu::SurfaceError::OutOfMemory) => return Err("the graphics card is out of memory".into()),
                Err(_) => {
                    window.ready_for = (0, 0); // set up again with the next frame
                    continue;
                }
            };
            let sheet = picture.painter.sheet.as_ref().unwrap();
            if window.group.as_ref().is_none_or(|g| g.0 != sheet.id) {
                window.group = Some((sheet.id, gpu.show_group(sheet, show)));
            }
            gpu.show(&target.texture.create_view(&Default::default()), show, &window.group.as_ref().unwrap().1);
            let surface = window.layer.wl_surface();
            if !window.asked {
                surface.frame(&self.handle, surface.clone());
                window.asked = true;
            }
            target.present();
            (window.shown, window.waiting) = (Some((size, picture.drawn)), Some(started));
        }
        let replaced = !self.windows.is_empty() && self.windows.iter().all(|w| w.shown.is_some());
        if replaced || self.retired_at.elapsed() > Duration::from_secs(5) {
            self.retired.clear();
        }
        self.pictures.retain(|key, _| keys.contains(key));
        Ok(())
    }

    /// Set up drawing on a window that is new or has changed its size.
    fn prepare(&mut self, i: usize) -> Result<(), String> {
        let window = &mut self.windows[i];
        let pixels = window.pixels();
        if window.placed != window.logical {
            // The size on the desktop can change while the number of pixels stays.
            if let Some(viewport) = &window.viewport {
                viewport.set_destination(window.logical.0 as i32, window.logical.1 as i32);
            }
            (window.placed, window.shown) = (window.logical, None);
        }
        if window.ready_for == pixels {
            return Ok(());
        }
        if window.screen.is_none() {
            let display = NonNull::new(self.connection.backend().display_ptr().cast()).ok_or("no display")?;
            let surface = NonNull::new(window.layer.wl_surface().id().as_ptr().cast()).ok_or("no surface")?;
            // SAFETY: the connection lives as long as the app, and a window drops `screen` before its surface.
            let screen = unsafe {
                self.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display)),
                    raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(surface)),
                })
            };
            window.screen = Some(screen.map_err(|e| e.to_string())?);
        }
        let screen = window.screen.as_ref().unwrap();
        if self.gpu.is_none() {
            let gpu = Gpu::new(self.instance.clone(), Some(screen))?;
            let info = gpu.adapter.get_info();
            println!("drawing with {}", info.name);
            if info.device_type == wgpu::DeviceType::Cpu {
                println!("this is not a graphics card, so the wallpaper will need much processor time");
            }
            // For example after a driver update: start again with a new connection to the card.
            gpu.device.set_device_lost_callback(|reason, text| {
                if reason != wgpu::DeviceLostReason::Destroyed {
                    eprintln!("graphics card lost: {text}");
                    std::process::exit(1);
                }
            });
            self.gpu = Some(gpu);
        }
        let gpu = self.gpu.as_ref().unwrap();
        let can = screen.get_capabilities(&gpu.adapter);
        // Colours are already prepared for the monitor, so no sRGB conversion.
        let format = can.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm));
        let format = format.or(can.formats.first().copied()).ok_or("this graphics card cannot draw on the desktop")?;
        self.show.entry(format).or_insert_with(|| gpu.show_pipeline(format));
        if window.format.replace(format) != Some(format) {
            window.group = None;
        }
        screen.configure(
            &gpu.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: pixels.0,
                height: pixels.1,
                // Never wait for the monitor here: `waiting` keeps the pace.
                present_mode: if can.present_modes.contains(&wgpu::PresentMode::Mailbox) { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo },
                desired_maximum_frame_latency: 1,
                alpha_mode: if can.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) { wgpu::CompositeAlphaMode::Opaque } else { wgpu::CompositeAlphaMode::Auto },
                view_formats: vec![],
            },
        );
        if window.viewport.is_none() {
            window.layer.wl_surface().set_buffer_scale(window.scale as i32);
        }
        (window.ready_for, window.shown) = (pixels, None);
        Ok(())
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, scale: i32) {
        let exact = self.scaler.is_some();
        if let Some(window) = self.window(surface).filter(|_| !exact) {
            (window.scale, window.waiting) = (scale.max(1) as f64, None);
        }
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        if let Some(window) = self.window(surface) {
            (window.waiting, window.asked) = (None, false);
        }
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.windows.retain(|w| w.layer != *layer);
        self.retired.retain(|w| w.layer != *layer);
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, new: LayerSurfaceConfigure, _: u32) {
        if let Some(window) = self.window(layer.wl_surface())
            && new.new_size.0 > 0
            && new.new_size.1 > 0
        {
            let output = window.output.clone();
            let real = self.real_pixels(&output, new.new_size);
            let Some(window) = self.window(layer.wl_surface()) else { return };
            window.real = real;
            // Draw soon: after a change of size the desktop waits for a new picture.
            (window.logical, window.waiting, window.shown) = (new.new_size, None, None);
        }
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.add_window(output, false);
        self.rebuild_at = Some(Instant::now() + LET_OTHERS_START);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        for i in 0..self.windows.len() {
            if self.windows[i].output == output {
                self.windows[i].real = self.real_pixels(&output, self.windows[i].logical);
            }
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.watches.retain(|w| w.output != output);
        self.windows.retain(|w| w.output != output);
        self.retired.retain(|w| w.output != output);
    }
}

impl Dispatch<WpFractionalScaleV1, WlSurface> for App {
    fn event(app: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, surface: &WlSurface, _: &Connection, _: &QueueHandle<Self>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(window) = app.window(surface)
        {
            (window.scale, window.waiting) = (scale as f64 / 120.0, None);
        }
    }
}

impl Dispatch<WlSeat, ()> for App {
    fn event(app: &mut Self, seat: &WlSeat, event: wl_seat::Event, _: &(), _: &Connection, handle: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event {
            if !has.contains(wl_seat::Capability::Pointer) {
                (app.pointer, app.watches) = (None, vec![]);
            } else if app.pointer.is_none() {
                app.pointer = Some(seat.get_pointer(handle, ()));
            }
        }
    }
}

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, WlOutput> for App {
    fn event(app: &mut Self, _: &ExtImageCopyCaptureCursorSessionV1, event: ext_image_copy_capture_cursor_session_v1::Event, output: &WlOutput, _: &Connection, _: &QueueHandle<Self>) {
        use ext_image_copy_capture_cursor_session_v1::Event;
        if let Some(watch) = app.watches.iter_mut().find(|w| w.output == *output) {
            // Only remembered: the next frame picks it up, however fast the mouse reports.
            match event {
                Event::Position { x, y } => watch.at = Some((x, y)),
                Event::Leave => watch.at = None,
                _ => {}
            }
        }
    }
}

/// The wallpaper's input region is empty, so nothing arrives here.
impl Dispatch<WlPointer, ()> for App {
    fn event(_: &mut Self, _: &WlPointer, _: <WlPointer as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

/// These have no events that matter.
macro_rules! silent {
    ($($kind:ty),*) => {$(
        impl Dispatch<$kind, ()> for App {
            fn event(_: &mut Self, _: &$kind, _: <$kind as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
silent!(WpViewporter, WpViewport, WpFractionalScaleManagerV1, CosmicSessionLockLayerManagerV1, ExtOutputImageCaptureSourceManagerV1, ExtImageCaptureSourceV1, ExtImageCopyCaptureManagerV1);

delegate_compositor!(App);
delegate_output!(App);
delegate_layer!(App);
delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reverse of how the compositor turns a place into the mode's pixels.
    #[test]
    fn turned_monitors() {
        let (x, y) = (0.2, 0.7);
        for (turn, (u, v)) in [
            (Transform::Normal, (x, y)),
            (Transform::_90, (1.0 - y, x)),
            (Transform::_180, (1.0 - x, 1.0 - y)),
            (Transform::_270, (y, 1.0 - x)),
            (Transform::Flipped, (1.0 - x, y)),
            (Transform::Flipped90, (y, x)),
            (Transform::Flipped180, (x, 1.0 - y)),
            (Transform::Flipped270, (1.0 - y, 1.0 - x)),
        ] {
            let got = upright(u, v, turn);
            assert!((got[0] - x).abs() < 1e-6 && (got[1] - y).abs() < 1e-6, "{turn:?} {got:?}");
        }
    }
}
