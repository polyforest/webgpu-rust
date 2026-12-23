//! Where pipelines are compiled: on threads of their own, or in a browser by the browser.

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn(job: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(job);
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use threads::spawn;

#[cfg(not(target_arch = "wasm32"))]
mod threads {
    use std::{
        panic::{AssertUnwindSafe, catch_unwind},
        sync::{Arc, LazyLock, Mutex, mpsc},
        thread,
    };

    type Job = Box<dyn FnOnce() + Send>;

    /// Threads that compile pipelines, leaving two cores for the game and its simulation.
    static POOL: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
        let (send, receive) = mpsc::channel::<Job>();
        let receive = Arc::new(Mutex::new(receive));
        let cores = thread::available_parallelism().map_or(4, |n| n.get());
        for i in 0..cores.saturating_sub(2).clamp(1, 8) {
            let receive = receive.clone();
            thread::Builder::new()
                .name(format!("webgpu-compile-{i}"))
                .spawn(move || {
                    loop {
                        let job = receive.lock().unwrap().recv();
                        let Ok(job) = job else { return };
                        // One bad pipeline must not take the thread with it.
                        if catch_unwind(AssertUnwindSafe(job)).is_err() {
                            log::error!("a pipeline compile panicked");
                        }
                    }
                })
                .expect("spawn a compile thread");
        }
        send
    });

    /// Runs `job` until it has finished on one of the threads.
    pub(crate) fn spawn(job: impl Future<Output = ()> + Send + 'static) {
        POOL.send(Box::new(|| crate::promise::block_on(job)))
            .expect("compile threads are running");
    }
}
