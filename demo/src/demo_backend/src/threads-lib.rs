use alloy::primitives::{keccak256};

use crate::ic_threads::Context;

/*
TODO:
- Support starting timers.
- Support listening to timers? Maybe. Although just using context might also be good.
- Maybe use a Promise API instead.
- Support async calls from within threads. (IC way)
- Support background async calls.
- Support migrating background async calls to next timer.

- Maybe rename it all to Job instead of Thread. Like a Job has a result.
- Add data to the JobContext.

*/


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
    /* 
    let thread = ic_threads::spawn(move |ctx: &mut Context| {
        ic_cdk::println!("Executing in thread {}", ctx.thread_id());
        ctx.spawn(move |ctx: &mut Context| {
            ic_cdk::println!("Executing in thread {}", ctx.thread_id());
            for i in 0..n {
                expensive_call();
                // ic_cdk::println!("Performance coutner: {}", ic_cdk::api::performance_counter(0));
                // insert a yield
            }
            ic_cdk::println!("Completed {} expensive calls", n);
            42
        });
        77
    });
    thread.id
    */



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
        static THREAD_ID_COUNTER: std::cell::RefCell<i32> = std::cell::RefCell::new(0);
    }

    fn get_next_thread_id() -> i32 {
        THREAD_ID_COUNTER.with_borrow_mut(|counter| {
            *counter += 1;
            *counter
        })
    }

    pub type ThreadId = i32;

    pub fn spawn(f: impl FnOnce(&mut Context) -> i32 + 'static) -> Thread {
        let thread_id = get_next_thread_id(); // In a real implementation, generate unique thread IDs.
        ic_cdk::println!("[{thread_id}] Thread scheduled");
        set_timer(Duration::from_secs(0), async move {
            ic_cdk::println!("[{thread_id}] Thread started");
            let mut context = Context { thread_id };
            f(&mut context);
            ic_cdk::println!("[{thread_id}] Thread finished. Storing result and invoking wakers...");
            RESULT.replace(Some(69));
            WAKER.with_borrow(|w| {
                if let Some(waker) = &*w {
                    ic_cdk::println!("Waking now!");
                    waker.wake_by_ref();
                }
            });

        });
        Thread{ id: thread_id }
    }

    pub struct Context {
        thread_id: ThreadId,
    }

    impl Context {
        pub fn thread_id(&self) -> ThreadId {
            self.thread_id
        }

        // TODO: Make time configurable.
        pub fn spawn(&mut self, f: impl FnOnce(&mut Context) -> i32 + 'static) {
            let new_thread = spawn(f);
            ic_cdk::println!(
                "[{}] Spawned new thread {}",
                self.thread_id,
                new_thread.id,
            );
        }
    }    

    pub struct Thread {
        pub id: ThreadId,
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
