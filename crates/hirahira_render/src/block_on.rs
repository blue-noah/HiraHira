//! Attende un future bloccando il thread: wgpu chiede l'adattatore e il dispositivo così.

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

/// Il risultato di `future`, aspettandolo su questo thread. Non usarlo nel browser, dove il
/// thread principale non può fermarsi.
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

    /// Un future che la prima volta non è pronto e si fa risvegliare da un altro thread.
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
