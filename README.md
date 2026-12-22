# webgpu-rust

The browser's WebGPU API for native Rust, on Metal (macOS), Vulkan (Linux, Windows) and
Direct3D 12 (Windows). It wraps [`wgpu`](https://github.com/gfx-rs/wgpu) in the web's object
model, so code written for `navigator.gpu` ports line by line.

```sh
cargo test   # draws and computes on this machine's GPU
```

`WGPU_BACKEND=vulkan` (or `metal`, `dx12`) picks a backend. See the crate's documentation for
where native differs from a browser.
