//! The browser's WebGPU API for Rust, natively and in the browser itself.
//!
//! Objects, method names and argument order follow the
//! [WebGPU specification](https://gpuweb.github.io/gpuweb/), in snake case, so code written for
//! `navigator.gpu` ports line by line. `wgpu` does the work underneath, on Metal (macOS), Vulkan
//! (Linux, Windows) and Direct3D 12 (Windows), and calls the browser's own WebGPU in one
//! (`wasm32-unknown-unknown`).
//!
//! Where native differs from a browser:
//! - Nothing presents by itself: call [`GpuCanvasContext::present`] at the end of a frame.
//! - Nothing pumps callbacks by itself: call [`GpuDevice::tick`] once a frame.
//! - A JavaScript promise is a [`Promise`], which can be polled, awaited or waited for.
//!
//! In a browser a render pass counts either what shows or its time. If it is to do both, it counts what shows.

#[cfg(target_arch = "wasm32")]
mod browser;
mod canvas;
mod device;
mod encoder;
mod gpu;
mod promise;
#[cfg(not(target_arch = "wasm32"))]
mod workers;

pub use canvas::{CanvasConfiguration, GpuCanvasContext};
pub use device::{GpuDevice, GpuQueue};
pub use encoder::{GpuCommandEncoder, GpuComputePassEncoder, GpuRenderPassEncoder};
pub use gpu::{Gpu, GpuAdapter, GpuDeviceDescriptor, GpuRequestAdapterOptions};
pub use promise::Promise;

/// The backing implementation, for what the web API doesn't cover.
pub use wgpu;

// Descriptors and enums already have the shape of the web's dictionaries.
pub use wgpu::{
    AddressMode as GpuAddressMode, BindGroup as GpuBindGroup,
    BindGroupDescriptor as GpuBindGroupDescriptor, BindGroupEntry as GpuBindGroupEntry,
    BindGroupLayout as GpuBindGroupLayout,
    BindGroupLayoutDescriptor as GpuBindGroupLayoutDescriptor,
    BindGroupLayoutEntry as GpuBindGroupLayoutEntry, BindingResource as GpuBindingResource,
    BindingType as GpuBindingType, BlendComponent as GpuBlendComponent,
    BlendFactor as GpuBlendFactor, BlendOperation as GpuBlendOperation,
    BlendState as GpuBlendState, Buffer as GpuBuffer, BufferBinding as GpuBufferBinding,
    BufferBindingType as GpuBufferBindingType, BufferDescriptor as GpuBufferDescriptor,
    BufferUsages as GpuBufferUsage, Color as GpuColor, ColorTargetState as GpuColorTargetState,
    ColorWrites as GpuColorWrite, CommandBuffer as GpuCommandBuffer,
    CompareFunction as GpuCompareFunction, ComputePassDescriptor as GpuComputePassDescriptor,
    ComputePipeline as GpuComputePipeline,
    ComputePipelineDescriptor as GpuComputePipelineDescriptor, DepthBiasState as GpuDepthBiasState,
    DepthStencilState as GpuDepthStencilState, DeviceLostReason as GpuDeviceLostReason,
    Error as GpuError, ErrorFilter as GpuErrorFilter, Extent3d as GpuExtent3d, Face as GpuCullMode,
    Features as GpuFeatures, FilterMode as GpuFilterMode, FragmentState as GpuFragmentState,
    FrontFace as GpuFrontFace, IndexFormat as GpuIndexFormat, Limits as GpuLimits,
    LoadOp as GpuLoadOp, MultisampleState as GpuMultisampleState, Operations as GpuOperations,
    Origin3d as GpuOrigin3d, PipelineCompilationOptions as GpuPipelineCompilationOptions,
    PipelineLayout as GpuPipelineLayout, PipelineLayoutDescriptor as GpuPipelineLayoutDescriptor,
    PowerPreference as GpuPowerPreference, PresentMode as GpuPresentMode,
    PrimitiveState as GpuPrimitiveState, PrimitiveTopology as GpuPrimitiveTopology,
    QuerySet as GpuQuerySet, QuerySetDescriptor as GpuQuerySetDescriptor,
    QueryType as GpuQueryType, RenderBundle as GpuRenderBundle,
    RenderBundleDescriptor as GpuRenderBundleDescriptor,
    RenderBundleEncoder as GpuRenderBundleEncoder,
    RenderBundleEncoderDescriptor as GpuRenderBundleEncoderDescriptor,
    RenderPassColorAttachment as GpuRenderPassColorAttachment,
    RenderPassDepthStencilAttachment as GpuRenderPassDepthStencilAttachment,
    RenderPassDescriptor as GpuRenderPassDescriptor, RenderPipeline as GpuRenderPipeline,
    RenderPipelineDescriptor as GpuRenderPipelineDescriptor, Sampler as GpuSampler,
    SamplerBindingType as GpuSamplerBindingType, SamplerDescriptor as GpuSamplerDescriptor,
    ShaderModule as GpuShaderModule, ShaderStages as GpuShaderStage,
    StencilFaceState as GpuStencilFaceState, StencilOperation as GpuStencilOperation,
    StencilState as GpuStencilState, StorageTextureAccess as GpuStorageTextureAccess,
    StoreOp as GpuStoreOp, TexelCopyBufferInfo as GpuTexelCopyBufferInfo,
    TexelCopyBufferLayout as GpuTexelCopyBufferLayout,
    TexelCopyTextureInfo as GpuTexelCopyTextureInfo, Texture as GpuTexture,
    TextureAspect as GpuTextureAspect, TextureDescriptor as GpuTextureDescriptor,
    TextureDimension as GpuTextureDimension, TextureFormat as GpuTextureFormat,
    TextureSampleType as GpuTextureSampleType, TextureUsages as GpuTextureUsage,
    TextureView as GpuTextureView, TextureViewDescriptor as GpuTextureViewDescriptor,
    TextureViewDimension as GpuTextureViewDimension, VertexAttribute as GpuVertexAttribute,
    VertexBufferLayout as GpuVertexBufferLayout, VertexFormat as GpuVertexFormat,
    VertexState as GpuVertexState, VertexStepMode as GpuVertexStepMode,
};
