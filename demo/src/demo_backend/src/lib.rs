use alloy::primitives::{keccak256};

#[ic_cdk::update]
fn expensive_traditional(n: u64) {
    for i in 0..n {
        expensive_call();
    }
    ic_cdk::println!("Completed {} expensive calls", n);
    ic_cdk::println!("Performance coutner: {}", ic_cdk::api::performance_counter(0));
}

#[ic_cdk::update]
async fn expensive_async(n: u64) -> i32 {
    let thread = ic_threads::spawn(move || {
        for i in 0..n {
            expensive_call();
            ic_cdk::println!("Performance coutner: {}", ic_cdk::api::performance_counter(0));
            // insert a yield
        }
        ic_cdk::println!("Completed {} expensive calls", n);
        77
    });
    ic_cdk::println!("Awaiting thread");
    let result = thread.await;
    ic_cdk::println!("Thread returned {}", result);
    result
}

/// Takes about one billion instructions to complete.
fn expensive_call() {
    for _ in 0..100_000 {
        keccak256(b"ic-threads-demo");
    }
}

mod ic_threads {
    use std::{future::Future, task::Waker, time::Duration};

    use ic_cdk_timers::set_timer;

    thread_local! {
        static WAKER: std::cell::RefCell<Option<Waker>> = std::cell::RefCell::new(None);
        static RESULT: std::cell::RefCell<Option<i32>> = std::cell::RefCell::new(None);
    }

    pub type ThreadId = i32;

    pub fn spawn(f: impl FnOnce() -> i32 + 'static) -> Thread {
        ic_cdk::println!("Thread scheduled");
        set_timer(Duration::from_secs(0), async move {
            ic_cdk::println!("Thread started");
            f();
            ic_cdk::println!("Thread finished. Storing result and invoking wakers...");
            RESULT.replace(Some(69));
            WAKER.with_borrow(|w| {
                if let Some(waker) = &*w {
                    ic_cdk::println!("Waking now!");
                    waker.wake_by_ref();
                }
            });

        });
        Thread{ id: 0 }
    }

    pub struct Thread {
        id: ThreadId,
    }

    impl Future for Thread {
        type Output = i32;

        fn poll(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Self::Output> {
            // For simplicity, we assume the thread is always ready.
            ic_cdk::println!("Thread polled");
            RESULT.with_borrow(|r| {
                if let Some(result) = &*r {
                    ic_cdk::println!("Result is ready: {}", result);
                    std::task::Poll::Ready(*result)
                } else {
                    ic_cdk::println!("Result not ready, storing waker");
                    WAKER.replace(Some(_cx.waker().clone()));
                    std::task::Poll::Pending
                }
            })
        }  
    }


}


// Enable Candid export
ic_cdk::export_candid!();
