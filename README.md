# webgpu-rust

The browser's WebGPU API for Rust, on Metal (macOS), Vulkan (Linux, Windows) and Direct3D 12
(Windows). In a browser it calls the browser's own WebGPU. It wraps [`wgpu`](https://github.com/gfx-rs/wgpu) in the web's object
model, so code written for `navigator.gpu` ports line by line.

## Using it

Released crates are on the [releases page](https://github.com/polyforest/webgpu-rust/releases), and cargo gets
them from there by itself. Say once in `.cargo/config.toml` where their index is:

```toml
[registries.webgpu-rust]
index = "sparse+https://polyforest.github.io/webgpu-rust/"
```

and then in `Cargo.toml`:

```toml
[dependencies]
webgpu = { version = "0.1", registry = "webgpu-rust" }
```

## Working on it

```sh
cargo test   # draws and computes on this machine's GPU
```

`WGPU_BACKEND=vulkan` (or `metal`, `dx12`) picks a backend. See the crate's documentation for
where native differs from a browser.

For browsers build it for `wasm32-unknown-unknown`, without threads. What would block
(`Promise::wait`, `GpuDevice::wait_idle`) isn't there, so code that builds for both can't hang.

```sh
cargo clippy --target wasm32-unknown-unknown -- -D warnings
```

## Releasing

Raise `version` in `Cargo.toml`, and commit it with `Cargo.lock`. Once CI passes on `main`, push a tag with the
version, such as `v0.2.0`. The [release workflow](.github/workflows/release.yml) tests and packs the crates, and adds
them to the index on the `crates` branch.
