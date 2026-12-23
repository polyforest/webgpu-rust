use crate::{
    GpuCanvasContext, GpuDevice, GpuFeatures, GpuLimits, GpuPowerPreference, GpuTextureFormat,
};
use wgpu::{CreateSurfaceError, RequestAdapterError, RequestDeviceError, SurfaceTarget};

/// `navigator.gpu`.
#[derive(Clone, Debug)]
pub struct Gpu {
    instance: wgpu::Instance,
}

#[derive(Default)]
pub struct GpuRequestAdapterOptions<'a> {
    pub power_preference: GpuPowerPreference,
    pub force_fallback_adapter: bool,
    /// The canvas the adapter must be able to draw to.
    pub compatible_canvas: Option<&'a GpuCanvasContext>,
}

#[derive(Default)]
pub struct GpuDeviceDescriptor<'a> {
    pub label: Option<&'a str>,
    pub required_features: GpuFeatures,
    /// The specification's defaults when left out, as on the web.
    pub required_limits: Option<GpuLimits>,
}

impl Default for Gpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Gpu {
    /// Uses the platform's own backends. `WGPU_BACKEND` (`metal`, `vulkan`, `dx12`) picks one.
    pub fn new() -> Self {
        let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        Self {
            instance: wgpu::Instance::new(descriptor),
        }
    }

    pub async fn request_adapter(
        &self,
        options: &GpuRequestAdapterOptions<'_>,
    ) -> Result<GpuAdapter, RequestAdapterError> {
        let adapter = self
            .instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: options.power_preference,
                force_fallback_adapter: options.force_fallback_adapter,
                compatible_surface: options
                    .compatible_canvas
                    .and_then(|canvas| canvas.surface()),
                apply_limit_buckets: false,
            })
            .await?;
        Ok(GpuAdapter {
            adapter,
            #[cfg(target_arch = "wasm32")]
            name: crate::browser::card(),
        })
    }

    /// `canvas.getContext("webgpu")` for a window. On macOS call it on the main thread.
    pub fn create_canvas_context(
        &self,
        window: impl Into<SurfaceTarget<'static>>,
    ) -> Result<GpuCanvasContext, CreateSurfaceError> {
        Ok(GpuCanvasContext::for_surface(
            self.instance.create_surface(window)?,
        ))
    }

    /// The format a canvas draws fastest in.
    pub fn get_preferred_canvas_format(&self) -> GpuTextureFormat {
        GpuTextureFormat::Bgra8Unorm
    }
}

#[derive(Clone, Debug)]
pub struct GpuAdapter {
    pub(crate) adapter: wgpu::Adapter,
    #[cfg(target_arch = "wasm32")]
    name: String,
}

impl GpuAdapter {
    pub fn features(&self) -> GpuFeatures {
        self.adapter.features()
    }

    pub fn limits(&self) -> GpuLimits {
        self.adapter.limits()
    }

    /// In a browser the name is made of what it tells of the vendor and the architecture.
    pub fn info(&self) -> wgpu::AdapterInfo {
        #[cfg(target_arch = "wasm32")]
        return wgpu::AdapterInfo {
            name: self.name.clone(),
            ..self.adapter.get_info()
        };
        #[cfg(not(target_arch = "wasm32"))]
        self.adapter.get_info()
    }

    pub async fn request_device(
        &self,
        descriptor: &GpuDeviceDescriptor<'_>,
    ) -> Result<GpuDevice, RequestDeviceError> {
        let (device, queue) = self
            .adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: descriptor.label,
                required_features: descriptor.required_features,
                required_limits: descriptor.required_limits.clone().unwrap_or_default(),
                ..Default::default()
            })
            .await?;
        Ok(GpuDevice::new(self.adapter.clone(), device, queue))
    }
}
