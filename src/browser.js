// What wgpu leaves out in a browser: it has no `createRenderPipelineAsync` or `createComputePipelineAsync`, and forgets
// about `occlusionQuerySet` and most of `GPUAdapterInfo`. `browser.rs` has the other half.

const { port1, port2 } = new MessageChannel()
/** How much of a turn describing pipelines may take, in milliseconds. */
const TURN = 6
let work
port1.onmessage = () => {
  const start = performance.now()
  while (work()) {
    if (performance.now() - start < TURN) continue
    port2.postMessage(undefined)
    return
  }
}
/** Calls `own` again and again, between frames, until it says that there is nothing left. */
export function pump(own) {
  work = own
  port2.postMessage(undefined)
}

/** What the next pipeline is to be, while one is only described. */
let described
let describes = false
/** What the next pipeline is, once it is there. */
let ready

export function describe(on) {
  describes = on
  if (on) described = undefined
}

/** Has the browser compile what was described last, beside the frames. */
export function compile(device) {
  if (!described) return Promise.reject(Error("no pipeline was described"))
  const { name, descriptor } = described
  described = undefined
  return device[`${name}Async`](descriptor)
}

/** `pipeline` is what the next call makes. */
export function adopt(pipeline) {
  ready = pipeline
}

/** Changes how a device makes pipelines, for wgpu. */
export function prepare(device) {
  for (const name of ["createRenderPipeline", "createComputePipeline"]) {
    const make = device[name].bind(device)
    device[name] = (descriptor) => {
      if (ready) {
        const own = ready
        ready = undefined
        return own
      }
      if (!describes) return make(descriptor)
      described = { name, descriptor }
      return {}
    }
  }
  const module = device.createShaderModule.bind(device)
  // A pipeline that is there already needs none, but wgpu wants one.
  device.createShaderModule = (descriptor) => (ready ? {} : module(descriptor))
}

/** Of the last adapter that the browser handed out. */
let info
const request = globalThis.GPU?.prototype.requestAdapter
if (request)
  GPU.prototype.requestAdapter = async function (options) {
    const adapter = await request.call(this, options)
    info = adapter?.info
    return adapter
  }
/** What that is, in words. Most browsers leave the description empty. */
export function card() {
  const { vendor, architecture, device, description } = info ?? {}
  return description || [vendor, architecture, device].filter(Boolean).join(" ")
}

// `browser.rs` hands the set over where wgpu looks for timestamps.
const begin = globalThis.GPUCommandEncoder?.prototype.beginRenderPass
if (begin)
  GPUCommandEncoder.prototype.beginRenderPass = function (descriptor) {
    const set = descriptor.timestampWrites?.querySet
    if (set?.type === "occlusion") {
      descriptor.occlusionQuerySet = set
      delete descriptor.timestampWrites
    }
    return begin.call(this, descriptor)
  }
