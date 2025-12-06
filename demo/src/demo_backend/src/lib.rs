use std::{ops::ControlFlow, time::Duration, usize::MIN};
use std::cmp::min;

use alloy::primitives::{keccak256};

use crate::ic_promise::{delay, spawn};

/*
TODO:
- Maybe rename to BackgroundTask? Or just IcFuture and actually implement Future.

- then_async()  => Maybe can also return Promise? By implementing a common Trait?
- then_asyncs() => Maybe need to spawn as migratory so we can move to another thread? Leave for long_running
    - Maybe call it Promise.join() or something? Or just within long_running_async actually
    - Or give a dynamic list of futures?
    - I don't think we need then_asyncs() if we have long_running_async(). But event_loop would be nice.
- reset_instruction_counter()?
- Promise.all()
- event_loop() <-- Each iteration, handle a resolved Future (of EventType) and return more.
    => Maybe not make it async? Otherwise could block the loop? Return async instead.
- Support panic handling? Would require actually keeping a reference though to scheduled timers.
  Maybe better to just let callers handle that themselves explicitly. Then the question becomes
  whether a Promise can ever be rejected actually?
- Use fib() with Nat as demo.
*/


/// Takes about one billion instructions to complete.
fn expensive_call() {
    for _ in 0..100_000 {
        keccak256(b"ic-promises-demo");
    }
}

/// Takes about 30 billion instructions to complete.
fn very_expensive_call() {
    for _ in 0..30 {
        expensive_call();
    }
}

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
    ic_cdk::println!("[canister method] enter");


    spawn()  // TODO: Add initial value
        .then(move |_| n)
        .long_running(|remaining| {
            let n = min(remaining, 10); // Process at most 10 calls per iteration
            for _ in 0..n {
                expensive_call();
            }
            let remaining = remaining - n;
            ic_cdk::println!("Completed {} expensive calls, {} remaining", n, remaining);
            ic_cdk::println!("Performance counter: {}", ic_cdk::api::performance_counter(0));
            if remaining == 0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(remaining)
            }
        })
        .then(|_| ic_cdk::println!("All done! Performance counter: {}", ic_cdk::api::performance_counter(0)) );


    /*
    spawn()
        .then(|_| ic_cdk::println!("Spawned") )
        .delay(Duration::from_secs(2))
        .then(|_| ic_cdk::println!("Instruction counter {}", ic_cdk::api::instruction_counter()) )
        .then(|_| very_expensive_call())
        .then(|_| ic_cdk::println!("Instruction counter {}", ic_cdk::api::instruction_counter()) )
        .respawn()
        .then(|_| ic_cdk::println!("Instruction counter {}", ic_cdk::api::instruction_counter()) )
        .then(|_| very_expensive_call())
        .then(|_| ic_cdk::println!("Instruction counter {}", ic_cdk::api::instruction_counter()) )
        .respawn()
        .then(|_| ic_cdk::println!("Instruction counter {}", ic_cdk::api::instruction_counter()) );
    */


    ic_cdk::println!("[canister method] exit");
    12
}



mod ic_promise {
    use core::{net, panic};
    use std::{cell::RefCell, ops::ControlFlow, rc::Rc, time::Duration};

    use ic_cdk_timers::set_timer;


    pub fn delay(duration: Duration) -> Promise<()> {
        let promise = Promise::<()>::new();
        let promise_copy = promise.clone();
        set_timer(duration, async move {
            // TODO: Create a top level resolve to make things cleaner.
            promise_copy.0.borrow_mut().resolve(());
        });
        promise
    }

    pub fn spawn() -> Promise<()> {
        delay(Duration::from_secs(0))
    }

    #[derive(Clone)]
    pub struct Promise<T>(Rc<RefCell<PromiseInner<T>>>);

    // Helper methods on PromiseRef for nice API
    impl<T: Clone + 'static> Promise<T> {
        fn new() -> Self {
            Promise(Rc::new(RefCell::new(PromiseInner::new())))
        }
        
        /// Returns a new Promise that applies the function `f` to the resolved value of this Promise.
        pub fn then<U: Clone + 'static>(self, f: impl FnOnce(T) -> U + 'static) -> Promise<U> {
            let next = Promise::<U>::new();
            let state = self.0.borrow().state.clone();
            match state {
                PromiseState::Pending => {
                    let next2 = next.clone();
                    let next3 = next.clone();
                    self.0.borrow_mut().on_success.push(Box::new(move |val| next2.resolve(f(val))));
                    self.0.borrow_mut().on_panic.push(Box::new(move |err| next3.reject(err)));
                }
                PromiseState::Fulfilled => {
                    let value = self.0.borrow().value.clone().unwrap();
                    next.resolve(f(value));
                }
                PromiseState::Rejected => {
                    let error = self.0.borrow().error.clone().unwrap();
                    next.reject(error);
                }
            }
            next
        }

        /// Variant of `then` where the handler returns another Promise that is flattened.
        pub fn then_promise<U: Clone + 'static>(self, f: impl FnOnce(T) -> Promise<U> + 'static) -> Promise<U> {
            let next = Promise::<U>::new();
            let next_clone = next.clone();
            self.then(move |val| next_clone.consume(f(val)) );
            next
        }

        /// Returns a new Promise that resolves to the same value after the specified delay.
        pub fn delay(self, duration: Duration) -> Promise<T> {
            self.then_promise(move |val| {
                delay(duration).then(move |_| val)
            })
        }

        /// Returns a new Promise that is resolved in a new cansiter method with 
        /// fresh instruction counter.
        pub fn respawn(self) -> Promise<T> {
            self.delay(Duration::from_secs(0))
        }

        /// Runs `f` repeatedly until it returns `ControlFlow::Break`.
        // TODO: configurable instruction limit.
        pub fn long_running<U: Clone + 'static>(self, f: impl Fn(T) -> ControlFlow<U, T> + 'static) -> Promise<U> {
            self.long_running_rc(Rc::new(f))
        }

        const MAX_INSTRUCTIONS: u64 = 30_000_000_000;

        /// Uses a single `Rc<dyn Fn>` to avoid infinite monomorphization of closure types.
        fn long_running_rc<U: Clone + 'static>(self, f: Rc<dyn Fn(T) -> ControlFlow<U, T>>) -> Promise<U> {
            let f_first = f.clone();
            self
                .then(move |val| f_first(val))
                .then_promise(move |val| {
                    let f_next = f.clone();
                    match val.clone() {
                        ControlFlow::Break(res) => Promise::resolved(res),
                        ControlFlow::Continue(next) => {
                            let next= Promise::resolved(next);
                            if (ic_cdk::api::instruction_counter()) > Self::MAX_INSTRUCTIONS {
                                // TODO: Move to a debug println macro.
                                ic_cdk::println!("Respawning to reset instruction counter at {}", ic_cdk::api::instruction_counter());
                                next.respawn().long_running_rc(f_next)
                            } else {
                                next.long_running_rc(f_next)
                            }
                        }
                    }
                })
        }

        fn resolve(&self, value: T) {
            self.0.borrow_mut().resolve(value);
        }

        fn reject(&self, error: String) {
            self.0.borrow_mut().reject(error);
        }

        // Sets the state of this Promise based on the provided previous one.
        fn consume(self, prev: Promise<T>) {
            // TODO: Handle rejections? Or we just get rid of them altogether?
            // Thing is that panic is really not a good idea on the IC. Only way
            // to detect is to keep a reference to the desired result and then check
            // whether that's missing.
            let next = self.clone();
            prev.then(move |val| next.resolve(val));
        }

        fn resolved(value: T) -> Self {
            let promise = Promise::new();
            promise.resolve(value);
            promise
        }
    }

    #[derive(Clone)]
    enum PromiseState {
        Pending,
        Fulfilled,
        Rejected,
    }

    struct PromiseInner<T> {
        state: PromiseState,
        value: Option<T>,
        error: Option<String>,
        on_success: Vec<Box<dyn FnOnce(T)>>,
        on_panic: Vec<Box<dyn FnOnce(String)>>,
    }

    impl<T: Clone> PromiseInner<T> {
        fn new() -> Self {
            PromiseInner {
                state: PromiseState::Pending,
                value: None,
                error: None,
                on_success: vec![],
                on_panic: vec![],
            }
        }

        fn resolve(&mut self, value: T) {
            if !matches!(self.state, PromiseState::Pending) {
                panic!("Cannot resolve a non-pending promise");
            }
            self.state = PromiseState::Fulfilled;
            self.value = Some(value.clone());
            for callback in self.on_success.drain(..) {
                callback(value.clone());
            }
        }

        fn reject(&mut self, error: String) {
            if !matches!(self.state, PromiseState::Pending) {
                panic!("Cannot reject a non-pending promise");
            }
            self.state = PromiseState::Rejected;
            self.error = Some(error.clone());
            for callback in self.on_panic.drain(..) {
                callback(error.clone());
            }
        }
    }
}

// Enable Candid export
ic_cdk::export_candid!();
