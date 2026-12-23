#[cfg(not(target_arch = "wasm32"))]
use crate::workers;
use crate::{promise::Promise, *};
use std::{borrow::Cow, cell::RefCell, sync::Arc};

thread_local! {
    /// Error scopes belong to the thread that pushed them.
    static SCOPES: RefCell<Vec<(wgpu::Device, wgpu::ErrorScopeGuard)>> = const { RefCell::new(Vec::new()) };
}

/// A cheap handle: clone it to share the device between threads.
#[derive(Clone, Debug)]
pub struct GpuDevice {
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub queue: GpuQueue,
}

impl GpuDevice {
    pub(crate) fn new(adapter: wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue) -> Self {
        #[cfg(target_arch = "wasm32")]
        crate::browser::prepare(&device);
        Self {
            adapter,
            device,
            queue: GpuQueue { queue },
        }
    }

    /// The device underneath, for what the web API doesn't cover.
    pub fn as_wgpu(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn features(&self) -> GpuFeatures {
        self.device.features()
    }

    pub fn limits(&self) -> GpuLimits {
        self.device.limits()
    }

    /// Runs the callbacks of finished work without blocking. Call it once a frame.
    pub fn tick(&self) {
        if let Err(error) = self.device.poll(wgpu::PollType::Poll) {
            log::error!("polling the device failed: {error}");
        }
    }

    /// Blocks until everything submitted has finished and its callbacks have run. A browser can't
    /// block: await [`GpuQueue::on_submitted_work_done`] there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_idle(&self) -> Result<(), wgpu::PollError> {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map(|_| ())
    }

    pub fn create_buffer(&self, descriptor: &GpuBufferDescriptor<'_>) -> GpuBuffer {
        self.device.create_buffer(descriptor)
    }

    pub fn create_texture(&self, descriptor: &GpuTextureDescriptor<'_>) -> GpuTexture {
        self.device.create_texture(descriptor)
    }

    pub fn create_sampler(&self, descriptor: &GpuSamplerDescriptor<'_>) -> GpuSampler {
        self.device.create_sampler(descriptor)
    }

    pub fn create_bind_group_layout(
        &self,
        descriptor: &GpuBindGroupLayoutDescriptor<'_>,
    ) -> GpuBindGroupLayout {
        self.device.create_bind_group_layout(descriptor)
    }

    pub fn create_pipeline_layout(
        &self,
        descriptor: &GpuPipelineLayoutDescriptor<'_>,
    ) -> GpuPipelineLayout {
        self.device.create_pipeline_layout(descriptor)
    }

    pub fn create_bind_group(&self, descriptor: &GpuBindGroupDescriptor<'_>) -> GpuBindGroup {
        self.device.create_bind_group(descriptor)
    }

    /// Compiles WGSL.
    pub fn create_shader_module<'a>(
        &self,
        label: Option<&str>,
        code: impl Into<Cow<'a, str>>,
    ) -> GpuShaderModule {
        self.device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label,
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
    }

    pub fn create_render_pipeline(
        &self,
        descriptor: &GpuRenderPipelineDescriptor<'_>,
    ) -> GpuRenderPipeline {
        self.device.create_render_pipeline(descriptor)
    }

    pub fn create_compute_pipeline(
        &self,
        descriptor: &GpuComputePipelineDescriptor<'_>,
    ) -> GpuComputePipeline {
        self.device.create_compute_pipeline(descriptor)
    }

    /// `createRenderPipelineAsync`. `create` runs on a compile thread, so it can translate its
    /// shader modules there too, which is most of the cost. Any error it raises rejects the promise.
    /// In a browser it runs between two frames, and must make one pipeline: the one that it returns.
    pub fn create_render_pipeline_async(
        &self,
        create: impl FnOnce(&GpuDevice) -> GpuRenderPipeline + Send + 'static,
    ) -> Promise<Result<GpuRenderPipeline, GpuError>> {
        self.compile(create)
    }

    /// `createComputePipelineAsync`; see [`create_render_pipeline_async`](Self::create_render_pipeline_async).
    pub fn create_compute_pipeline_async(
        &self,
        create: impl FnOnce(&GpuDevice) -> GpuComputePipeline + Send + 'static,
    ) -> Promise<Result<GpuComputePipeline, GpuError>> {
        self.compile(create)
    }

    #[cfg(target_arch = "wasm32")]
    fn compile<T: crate::browser::Pipeline + 'static>(
        &self,
        create: impl FnOnce(&GpuDevice) -> T + 'static,
    ) -> Promise<Result<T, GpuError>> {
        let (promise, resolver) = Promise::new();
        let device = self.clone();
        crate::browser::later(move || {
            // These catch what is wrong with its shaders, and tell more about it than the pipeline.
            let internal = device.device.push_error_scope(GpuErrorFilter::Internal);
            let validation = device.device.push_error_scope(GpuErrorFilter::Validation);
            let made = crate::browser::start(&device, Box::new(create));
            let (invalid, failed) = (validation.pop(), internal.pop());
            promise::settle(async move {
                let made = made.await;
                let (invalid, failed) = (invalid.await, failed.await);
                resolver.resolve(invalid.or(failed).map_or(made, Err));
            });
        });
        promise
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn compile<T: Send + 'static>(
        &self,
        create: impl FnOnce(&GpuDevice) -> T + Send + 'static,
    ) -> Promise<Result<T, GpuError>> {
        let (promise, resolver) = Promise::new();
        let device = self.clone();
        workers::spawn(async move {
            let internal = device.device.push_error_scope(GpuErrorFilter::Internal);
            let validation = device.device.push_error_scope(GpuErrorFilter::Validation);
            let pipeline = create(&device);
            // Both are popped before either is awaited, as others may push theirs meanwhile.
            let (invalid, failed) = (validation.pop(), internal.pop());
            let (invalid, failed) = (invalid.await, failed.await);
            resolver.resolve(match invalid.or(failed) {
                Some(error) => Err(error),
                None => Ok(pipeline),
            });
        });
        promise
    }

    pub fn create_command_encoder(&self, label: Option<&str>) -> GpuCommandEncoder {
        GpuCommandEncoder {
            encoder: self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label }),
        }
    }

    pub fn create_render_bundle_encoder<'a>(
        &self,
        descriptor: &GpuRenderBundleEncoderDescriptor<'_>,
    ) -> GpuRenderBundleEncoder<'a> {
        self.device.create_render_bundle_encoder(descriptor)
    }

    pub fn create_query_set(&self, descriptor: &GpuQuerySetDescriptor<'_>) -> GpuQuerySet {
        self.device.create_query_set(descriptor)
    }

    /// Catches errors raised on this thread until the matching [`pop_error_scope`](Self::pop_error_scope).
    pub fn push_error_scope(&self, filter: GpuErrorFilter) {
        let guard = self.device.push_error_scope(filter);
        SCOPES.with_borrow_mut(|scopes| scopes.push((self.device.clone(), guard)));
    }

    /// The first error the innermost scope of this device caught. The scope ends at once; natively
    /// so does the promise.
    ///
    /// # Panics
    /// If this thread has no scope open on this device.
    pub fn pop_error_scope(&self) -> Promise<Option<GpuError>> {
        let guard = SCOPES.with_borrow_mut(|scopes| {
            let top = scopes
                .iter()
                .rposition(|(device, _)| *device == self.device);
            scopes
                .remove(top.expect("no error scope is open on this thread"))
                .1
        });
        let (promise, resolver) = Promise::new();
        let popped = guard.pop();
        promise::settle(async move { resolver.resolve(popped.await) });
        promise
    }

    /// `device.onuncapturederror`.
    pub fn on_uncaptured_error(&self, handler: impl Fn(GpuError) + Send + Sync + 'static) {
        self.device.on_uncaptured_error(Arc::new(handler));
    }

    /// `device.lost`.
    pub fn on_lost(&self, handler: impl Fn(crate::GpuDeviceLostReason, String) + Send + 'static) {
        self.device.set_device_lost_callback(handler);
    }

    pub fn destroy(&self) {
        self.device.destroy();
    }

    /// `buffer.mapAsync(GPUMapMode.READ)` and a copy of what it holds. A [`tick`](Self::tick)
    /// after the GPU has finished settles it.
    pub fn read_buffer(&self, buffer: &GpuBuffer) -> Promise<Result<Vec<u8>, String>> {
        let (promise, resolver) = Promise::new();
        let mapped = buffer.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let bytes = result.map_err(|error| error.to_string()).and_then(|()| {
                let bytes = mapped.get_mapped_range(..).map(|view| view.to_vec());
                mapped.unmap();
                bytes.map_err(|error| error.to_string())
            });
            resolver.resolve(bytes);
        });
        promise
    }
}

/// `device.queue`.
#[derive(Clone, Debug)]
pub struct GpuQueue {
    pub(crate) queue: wgpu::Queue,
}

impl GpuQueue {
    pub fn as_wgpu(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn submit(&self, commands: impl IntoIterator<Item = GpuCommandBuffer>) {
        self.queue.submit(commands);
    }

    pub fn write_buffer(&self, buffer: &GpuBuffer, offset: u64, data: &[u8]) {
        self.queue.write_buffer(buffer, offset, data);
    }

    pub fn write_texture(
        &self,
        destination: GpuTexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: GpuTexelCopyBufferLayout,
        size: GpuExtent3d,
    ) {
        self.queue.write_texture(destination, data, layout, size);
    }

    /// Settled by a [`GpuDevice::tick`] after everything submitted so far has finished.
    pub fn on_submitted_work_done(&self) -> Promise<()> {
        let (promise, resolver) = Promise::new();
        self.queue
            .on_submitted_work_done(move || resolver.resolve(()));
        promise
    }
}
