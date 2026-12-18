//! Awaits a future by blocking the thread: this is how wgpu requests the adapter and the device.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// The result of `future`, awaiting it on this thread. Do not use it in the browser, where the
/// main thread cannot stop.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A future that is not ready the first time and gets woken up by another thread.
    struct Later(Mutex<bool>);

    impl Future for &Later {
        type Output = u8;

        fn poll(self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<u8> {
            let mut ready = self.0.lock().unwrap();
            if *ready {
                return Poll::Ready(7);
            }
            *ready = true;
            let waker = context.waker().clone();
            thread::spawn(move || waker.wake());
            Poll::Pending
        }
    }

    #[test]
    fn a_ready_future_returns_at_once() {
        assert_eq!(block_on(async { 3 }), 3);
    }

    #[test]
    fn a_pending_future_is_awaited() {
        let later = Later(Mutex::new(false));
        assert_eq!(block_on(&later), 7);
    }
}
