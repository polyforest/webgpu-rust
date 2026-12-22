use crate::*;
use wgpu::{CurrentSurfaceTexture, SurfaceTexture};

#[derive(Clone, Debug)]
pub struct CanvasConfiguration {
    pub format: GpuTextureFormat,
    pub usage: GpuTextureUsage,
    /// Formats views of the canvas's texture may use, such as the sRGB twin of `format`.
    pub view_formats: Vec<GpuTextureFormat>,
    pub width: u32,
    pub height: u32,
    pub present_mode: GpuPresentMode,
}

impl CanvasConfiguration {
    pub fn new(format: GpuTextureFormat, width: u32, height: u32) -> Self {
        Self {
            format,
            usage: GpuTextureUsage::RENDER_ATTACHMENT,
            view_formats: Vec::new(),
            width,
            height,
            present_mode: GpuPresentMode::AutoVsync,
        }
    }
}

enum Target {
    Window {
        surface: wgpu::Surface<'static>,
        frame: Option<SurfaceTexture>,
    },
    /// Keeps its texture between frames, to read back.
    Offscreen(Option<GpuTexture>),
}

/// `GPUCanvasContext`: what a window (or an offscreen image) shows.
pub struct GpuCanvasContext {
    target: Target,
    configured: Option<(GpuDevice, CanvasConfiguration)>,
}

impl GpuCanvasContext {
    pub(crate) fn for_surface(surface: wgpu::Surface<'static>) -> Self {
        Self {
            target: Target::Window {
                surface,
                frame: None,
            },
            configured: None,
        }
    }

    /// An `OffscreenCanvas`, for tests and captures.
    pub fn offscreen() -> Self {
        Self {
            target: Target::Offscreen(None),
            configured: None,
        }
    }

    pub(crate) fn surface(&self) -> Option<&wgpu::Surface<'static>> {
        match &self.target {
            Target::Window { surface, .. } => Some(surface),
            Target::Offscreen(_) => None,
        }
    }

    pub fn configuration(&self) -> Option<&CanvasConfiguration> {
        self.configured
            .as_ref()
            .map(|(_, configuration)| configuration)
    }

    /// Sizes are in physical pixels and at least 1. The usage, vsync and view formats fall back to
    /// what the window supports.
    pub fn configure(&mut self, device: &GpuDevice, mut configuration: CanvasConfiguration) {
        let largest = device.limits().max_texture_dimension_2d;
        configuration.width = configuration.width.clamp(1, largest);
        configuration.height = configuration.height.clamp(1, largest);
        match &mut self.target {
            Target::Window { surface, frame } => {
                *frame = None; // It must be gone before the surface changes.
                let can = surface.get_capabilities(&device.adapter);
                configuration.usage &= can.usages;
                surface.configure(
                    &device.device,
                    &wgpu::SurfaceConfiguration {
                        usage: configuration.usage,
                        format: configuration.format,
                        color_space: wgpu::SurfaceColorSpace::Auto,
                        width: configuration.width,
                        height: configuration.height,
                        present_mode: configuration.present_mode,
                        desired_maximum_frame_latency: 2,
                        alpha_mode: wgpu::CompositeAlphaMode::Auto,
                        view_formats: configuration.view_formats.clone(),
                    },
                );
            }
            Target::Offscreen(texture) => {
                *texture = Some(device.create_texture(&GpuTextureDescriptor {
                    label: Some("offscreen canvas"),
                    size: GpuExtent3d {
                        width: configuration.width,
                        height: configuration.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: GpuTextureDimension::D2,
                    format: configuration.format,
                    usage: configuration.usage | GpuTextureUsage::COPY_SRC,
                    view_formats: &configuration.view_formats,
                    texture_binding_view_dimension: None,
                }));
            }
        }
        self.configured = Some((device.clone(), configuration));
    }

    /// The texture to draw this frame into: the same one until [`present`](Self::present).
    /// `None` means skip the frame (the window is hidden or changing).
    ///
    /// # Panics
    /// If the context hasn't been configured.
    pub fn get_current_texture(&mut self) -> Option<GpuTexture> {
        let (device, configuration) = self.configured.clone().expect("configure the canvas first");
        for _ in 0..2 {
            match &mut self.target {
                Target::Offscreen(texture) => return texture.clone(),
                Target::Window {
                    frame: Some(frame), ..
                } => return Some(frame.texture.clone()),
                Target::Window { surface, frame } => match surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(next)
                    | CurrentSurfaceTexture::Suboptimal(next) => {
                        let texture = next.texture.clone();
                        *frame = Some(next);
                        return Some(texture);
                    }
                    CurrentSurfaceTexture::Outdated => {}
                    CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                        return None;
                    }
                    lost => {
                        log::warn!("the canvas has no texture: {lost:?}");
                        return None;
                    }
                },
            }
            self.configure(&device, configuration.clone());
        }
        None
    }

    /// What an offscreen canvas holds.
    pub fn offscreen_texture(&self) -> Option<&GpuTexture> {
        match &self.target {
            Target::Offscreen(texture) => texture.as_ref(),
            Target::Window { .. } => None,
        }
    }

    /// Shows what was drawn. A browser does this by itself at the end of a task.
    pub fn present(&mut self) {
        if let (Target::Window { frame, .. }, Some((device, _))) =
            (&mut self.target, &self.configured)
            && let Some(frame) = frame.take()
        {
            device.queue.queue.present(frame);
        }
    }
}
