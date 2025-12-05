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
fn expensive_async(n: u64) -> i32 {
    ic_threads::spawn(move || {
        for i in 0..n {
            expensive_call();
            ic_cdk::println!("Performance coutner: {}", ic_cdk::api::performance_counter(0));
            // insert a yield
        }
        ic_cdk::println!("Completed {} expensive calls", n);
        n
    })
}

/// Takes about one billion instructions to complete.
fn expensive_call() {
    for _ in 0..100_000 {
        keccak256(b"ic-threads-demo");
    }
}

mod ic_threads {
    use std::time::Duration;

    use ic_cdk_timers::set_timer;

    pub type ThreadId = i32;

    pub fn spawn<R>(f: impl FnOnce() -> R + 'static) -> ThreadId {
        ic_cdk::println!("Thread scheduled");
        //let f_pinned = Box::pin(f);
        set_timer(Duration::from_secs(0), async move {
            ic_cdk::println!("Thread started");
            f();
            ic_cdk::println!("Thread finished");
        });
        1 // Dummy thread ID
    }
}


// Enable Candid export
ic_cdk::export_candid!();
