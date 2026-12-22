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

pub(crate) fn run(job: impl FnOnce() + Send + 'static) {
    POOL.send(Box::new(job))
        .expect("compile threads are running");
}
