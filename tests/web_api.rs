//! Runs on the machine's real GPU.
use webgpu::*;

fn device() -> GpuDevice {
    pollster::block_on(async {
        let adapter = Gpu::new()
            .request_adapter(&Default::default())
            .await
            .expect("an adapter");
        adapter
            .request_device(&Default::default())
            .await
            .expect("a device")
    })
}

fn read(device: &GpuDevice, buffer: &GpuBuffer) -> Vec<u8> {
    let bytes = device.read_buffer(buffer);
    device.wait_idle().unwrap();
    bytes.try_take().expect("mapped once idle").unwrap()
}

const DOUBLE: &str = "
@group(0) @binding(0) var<storage, read_write> data: array<u32>;
@compute @workgroup_size(4) fn main(@builtin(global_invocation_id) id: vec3u) { data[id.x] *= 2; }";

fn compute(
    device: &GpuDevice,
    code: &'static str,
) -> Promise<Result<GpuComputePipeline, GpuError>> {
    device.create_compute_pipeline_async(move |device| {
        let module = device.create_shader_module(None, code);
        device.create_compute_pipeline(&GpuComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        })
    })
}

#[test]
fn computes_and_reads_back() {
    let device = device();
    let pipeline = compute(&device, DOUBLE).wait().unwrap();
    let buffer = |usage| {
        device.create_buffer(&GpuBufferDescriptor {
            label: None,
            size: 16,
            usage,
            mapped_at_creation: false,
        })
    };
    let data =
        buffer(GpuBufferUsage::STORAGE | GpuBufferUsage::COPY_SRC | GpuBufferUsage::COPY_DST);
    let copy = buffer(GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST);
    device
        .queue
        .write_buffer(&data, 0, bytemuck::cast_slice(&[1u32, 2, 3, 4]));
    let group = device.create_bind_group(&GpuBindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[GpuBindGroupEntry {
            binding: 0,
            resource: data.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(None);
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(1, 1, 1);
    pass.end();
    encoder.copy_buffer_to_buffer(&data, 0, &copy, 0, 16);
    device.queue.submit([encoder.finish()]);
    assert_eq!(
        bytemuck::cast_slice::<u8, u32>(&read(&device, &copy)),
        [2, 4, 6, 8]
    );
}

#[test]
fn a_bad_pipeline_rejects_its_promise() {
    let device = device();
    assert!(
        compute(
            &device,
            "@compute @workgroup_size(1) fn main() { nonsense(); }"
        )
        .wait()
        .is_err()
    );
    // The thread that compiled it still works.
    assert!(compute(&device, DOUBLE).wait().is_ok());
}

#[test]
fn error_scopes_nest() {
    let device = device();
    device.push_error_scope(GpuErrorFilter::Validation);
    device.push_error_scope(GpuErrorFilter::Validation);
    device.create_buffer(&GpuBufferDescriptor {
        label: None,
        size: 4,
        usage: GpuBufferUsage::MAP_READ | GpuBufferUsage::MAP_WRITE | GpuBufferUsage::STORAGE,
        mapped_at_creation: false,
    });
    assert!(device.pop_error_scope().wait().is_some());
    assert!(device.pop_error_scope().wait().is_none());
}

#[test]
fn draws_to_an_offscreen_canvas() {
    const SIZE: u32 = 64; // 256 bytes a row, the copy alignment.
    let device = device();
    let format = GpuTextureFormat::Rgba8Unorm;
    let mut canvas = GpuCanvasContext::offscreen();
    canvas.configure(&device, CanvasConfiguration::new(format, SIZE, SIZE));
    let pipeline = device
        .create_render_pipeline_async(move |device| {
            let module = device.create_shader_module(
                None,
                "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
                    // The left half of the canvas.
                    let x = f32(i % 2) - 1; let y = f32(i / 2) * 2 - 1;
                    return vec4f(x, y, 0, 1);
                }
                @fragment fn fs() -> @location(0) vec4f { return vec4f(1, 0, 0, 1); }",
            );
            device.create_render_pipeline(&GpuRenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: GpuVertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: GpuPrimitiveState {
                    topology: GpuPrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(GpuFragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
        .wait()
        .unwrap();
    let texture = canvas.get_current_texture().unwrap();
    let view = texture.create_view(&Default::default());
    let copy = device.create_buffer(&GpuBufferDescriptor {
        label: None,
        size: (SIZE * SIZE * 4) as u64,
        usage: GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(None);
    let mut pass = encoder.begin_render_pass(&GpuRenderPassDescriptor {
        color_attachments: &[Some(GpuRenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: GpuOperations {
                load: GpuLoadOp::Clear(GpuColor::BLUE),
                store: GpuStoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    pass.draw(4, 1, 0, 0);
    pass.end();
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        GpuTexelCopyBufferInfo {
            buffer: &copy,
            layout: GpuTexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    device.queue.submit([encoder.finish()]);
    canvas.present();
    let pixels = read(&device, &copy);
    let row = &pixels[(SIZE * 4 * 32) as usize..];
    assert_eq!(row[..4], [255, 0, 0, 255]);
    assert_eq!(row[(SIZE as usize - 1) * 4..][..4], [0, 0, 255, 255]);
}
