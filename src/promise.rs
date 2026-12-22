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
/// `.await` it, or block a worker thread on it with [`wait`](Self::wait).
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
    /// need another thread ticking the device; pipelines don't.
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
