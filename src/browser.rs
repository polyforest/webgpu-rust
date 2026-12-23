//! What wgpu leaves out in a browser: pipelines that are compiled beside the frames, occlusion queries, and what the
//! graphics card is. wgpu calls the browser's own objects, so `browser.js` can step in between.

use crate::*;
use std::{cell::RefCell, collections::VecDeque};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(module = "/src/browser.js")]
extern "C" {
    fn pump(work: &JsValue);
    fn describe(on: bool);
    #[wasm_bindgen(catch)]
    fn compile(device: &JsValue) -> Result<js_sys::Promise, JsValue>;
    fn adopt(pipeline: &JsValue);
    #[wasm_bindgen(js_name = prepare)]
    fn change(device: &JsValue);
    /// The name of the adapter that was requested last.
    pub(crate) fn card() -> String;
}

type Job = Box<dyn FnOnce()>;

thread_local! {
    static JOBS: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
    static WORK: JsValue = Closure::<dyn FnMut() -> bool>::new(|| {
        // Others may be added by this one.
        let job = JOBS.with_borrow_mut(VecDeque::pop_front);
        if let Some(job) = job {
            job();
        }
        JOBS.with_borrow(|jobs| !jobs.is_empty())
    })
    .into_js_value();
}

/// Has it done between two frames, after those that were asked for before.
pub(crate) fn later(job: impl FnOnce() + 'static) {
    let first = JOBS.with_borrow_mut(|jobs| {
        jobs.push_back(Box::new(job));
        jobs.len() == 1
    });
    if first {
        WORK.with(pump);
    }
}

/// For every device, before it makes any pipeline.
pub(crate) fn prepare(device: &wgpu::Device) {
    if let Some(own) = device.as_webgpu() {
        change(own.as_ref());
    }
}

/// A kind of pipeline.
pub(crate) trait Pipeline: Sized {
    /// Has wgpu make one, whatever it is.
    fn any(device: &wgpu::Device) -> Self;
}

fn module(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl("".into()),
    })
}

impl Pipeline for GpuRenderPipeline {
    fn any(device: &wgpu::Device) -> Self {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module(device),
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        })
    }
}

impl Pipeline for GpuComputePipeline {
    fn any(device: &wgpu::Device) -> Self {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module(device),
            entry_point: None,
            compilation_options: Default::default(),
            cache: None,
        })
    }
}

/// Starts to compile the pipeline that `create` asks for.
pub(crate) fn start<T: Pipeline + 'static>(
    device: &GpuDevice,
    create: Box<dyn FnOnce(&GpuDevice) -> T>,
) -> impl Future<Output = Result<T, GpuError>> + use<T> {
    describe(true);
    // Only what it was to be matters.
    drop(create(device));
    describe(false);
    let device = device.device.clone();
    let made = device
        .as_webgpu()
        .ok_or_else(|| JsValue::from_str("this device isn't the browser's"))
        .and_then(|own| compile(own.as_ref()));
    async move {
        let made = match made {
            Ok(promise) => JsFuture::from(promise).await,
            Err(error) => Err(error),
        };
        match made {
            Ok(pipeline) => {
                adopt(&pipeline);
                Ok(T::any(&device))
            }
            Err(error) => {
                let description = js_sys::Reflect::get(&error, &"message".into())
                    .ok()
                    .and_then(|own| own.as_string())
                    .unwrap_or_else(|| format!("{error:?}"));
                let source = description.clone().into();
                Err(GpuError::Validation {
                    source,
                    description,
                })
            }
        }
    }
}
