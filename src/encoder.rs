use crate::*;
use std::ops::{Deref, DerefMut};

/// Records commands. Copies and debug groups come from [`wgpu::CommandEncoder`], which it derefs to.
#[derive(Debug)]
pub struct GpuCommandEncoder {
    pub(crate) encoder: wgpu::CommandEncoder,
}

impl GpuCommandEncoder {
    /// End the pass (or drop it) before recording anything else on this encoder.
    pub fn begin_render_pass(
        &mut self,
        descriptor: &GpuRenderPassDescriptor<'_>,
    ) -> GpuRenderPassEncoder {
        // wgpu forgets this set in a browser. `browser.js` takes it from where the timestamps go.
        #[cfg(target_arch = "wasm32")]
        let descriptor = &GpuRenderPassDescriptor {
            timestamp_writes: descriptor
                .occlusion_query_set
                .map(|query_set| wgpu::RenderPassTimestampWrites {
                    query_set,
                    beginning_of_pass_write_index: None,
                    end_of_pass_write_index: None,
                })
                .or(descriptor.timestamp_writes.clone()),
            ..descriptor.clone()
        };
        GpuRenderPassEncoder {
            pass: self.encoder.begin_render_pass(descriptor).forget_lifetime(),
        }
    }

    /// End the pass (or drop it) before recording anything else on this encoder.
    pub fn begin_compute_pass(
        &mut self,
        descriptor: &GpuComputePassDescriptor<'_>,
    ) -> GpuComputePassEncoder {
        GpuComputePassEncoder {
            pass: self
                .encoder
                .begin_compute_pass(descriptor)
                .forget_lifetime(),
        }
    }

    pub fn finish(self) -> GpuCommandBuffer {
        self.encoder.finish()
    }
}

impl Deref for GpuCommandEncoder {
    type Target = wgpu::CommandEncoder;
    fn deref(&self) -> &Self::Target {
        &self.encoder
    }
}

impl DerefMut for GpuCommandEncoder {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.encoder
    }
}

/// Draws take the web's arguments: counts first, then where to start.
#[derive(Debug)]
pub struct GpuRenderPassEncoder {
    pass: wgpu::RenderPass<'static>,
}

impl GpuRenderPassEncoder {
    pub fn set_pipeline(&mut self, pipeline: &GpuRenderPipeline) {
        self.pass.set_pipeline(pipeline);
    }

    pub fn set_bind_group(&mut self, index: u32, group: &GpuBindGroup, dynamic_offsets: &[u32]) {
        self.pass.set_bind_group(index, group, dynamic_offsets);
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, buffer: &GpuBuffer, offset: u64) {
        self.pass.set_vertex_buffer(slot, buffer.slice(offset..));
    }

    pub fn set_index_buffer(&mut self, buffer: &GpuBuffer, format: GpuIndexFormat, offset: u64) {
        self.pass.set_index_buffer(buffer.slice(offset..), format);
    }

    pub fn draw(&mut self, vertices: u32, instances: u32, first_vertex: u32, first_instance: u32) {
        self.pass.draw(
            first_vertex..first_vertex + vertices,
            first_instance..first_instance + instances,
        );
    }

    pub fn draw_indexed(
        &mut self,
        indices: u32,
        instances: u32,
        first_index: u32,
        base_vertex: i32,
        first_instance: u32,
    ) {
        self.pass.draw_indexed(
            first_index..first_index + indices,
            base_vertex,
            first_instance..first_instance + instances,
        );
    }

    pub fn draw_indirect(&mut self, buffer: &GpuBuffer, offset: u64) {
        self.pass.draw_indirect(buffer, offset);
    }

    pub fn draw_indexed_indirect(&mut self, buffer: &GpuBuffer, offset: u64) {
        self.pass.draw_indexed_indirect(buffer, offset);
    }

    pub fn set_viewport(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        min_depth: f32,
        max_depth: f32,
    ) {
        self.pass
            .set_viewport(x, y, width, height, min_depth, max_depth);
    }

    pub fn set_scissor_rect(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.pass.set_scissor_rect(x, y, width, height);
    }

    pub fn set_blend_constant(&mut self, color: GpuColor) {
        self.pass.set_blend_constant(color);
    }

    pub fn set_stencil_reference(&mut self, reference: u32) {
        self.pass.set_stencil_reference(reference);
    }

    pub fn execute_bundles<'a>(&mut self, bundles: impl IntoIterator<Item = &'a GpuRenderBundle>) {
        self.pass.execute_bundles(bundles);
    }

    pub fn begin_occlusion_query(&mut self, index: u32) {
        self.pass.begin_occlusion_query(index);
    }

    pub fn end_occlusion_query(&mut self) {
        self.pass.end_occlusion_query();
    }

    pub fn end(self) {}
}

#[derive(Debug)]
pub struct GpuComputePassEncoder {
    pass: wgpu::ComputePass<'static>,
}

impl GpuComputePassEncoder {
    pub fn set_pipeline(&mut self, pipeline: &GpuComputePipeline) {
        self.pass.set_pipeline(pipeline);
    }

    pub fn set_bind_group(&mut self, index: u32, group: &GpuBindGroup, dynamic_offsets: &[u32]) {
        self.pass.set_bind_group(index, group, dynamic_offsets);
    }

    pub fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32) {
        self.pass.dispatch_workgroups(x, y, z);
    }

    pub fn dispatch_workgroups_indirect(&mut self, buffer: &GpuBuffer, offset: u64) {
        self.pass.dispatch_workgroups_indirect(buffer, offset);
    }

    pub fn end(self) {}
}
