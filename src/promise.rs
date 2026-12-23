use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Condvar, Mutex},
    task::{Context, Poll, Waker},
};

struct State<T> {
    value: Option<T>,
    waker: Option<Waker>,
}

struct Shared<T> {
    state: Mutex<State<T>>,
    settled: Condvar,
}

/// A value that arrives later. Poll it from a frame loop with [`try_take`](Self::try_take),
/// `.await` it, or natively block a worker thread on it with `wait`.
pub struct Promise<T>(Arc<Shared<T>>);

pub(crate) struct Resolver<T>(Arc<Shared<T>>);

impl<T> Promise<T> {
    pub(crate) fn new() -> (Self, Resolver<T>) {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                value: None,
                waker: None,
            }),
            settled: Condvar::new(),
        });
        (Self(shared.clone()), Resolver(shared))
    }

    /// Takes the value if it has arrived. It can be taken once.
    pub fn try_take(&self) -> Option<T> {
        self.0.state.lock().unwrap().value.take()
    }

    /// Blocks until the value arrives. Promises settled by [`GpuDevice::tick`](crate::GpuDevice::tick)
    /// need another thread ticking the device; pipelines don't. A browser can't block.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(self) -> T {
        let mut state = self.0.state.lock().unwrap();
        loop {
            if let Some(value) = state.value.take() {
                return value;
            }
            state = self.0.settled.wait(state).unwrap();
        }
    }
}

impl<T> Resolver<T> {
    pub(crate) fn resolve(self, value: T) {
        let waker = {
            let mut state = self.0.state.lock().unwrap();
            state.value = Some(value);
            state.waker.take()
        };
        self.0.settled.notify_all();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Future for Promise<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut state = self.0.state.lock().unwrap();
        match state.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                state.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

/// Has something settle that the browser, and natively nobody, needs time for.
#[cfg(target_arch = "wasm32")]
pub(crate) fn settle(future: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(future);
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn settle(future: impl Future<Output = ()>) {
    block_on(future);
}

/// Error scopes settle at once natively; this only unwraps their future.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}
