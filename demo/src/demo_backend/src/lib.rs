use std::{ops::ControlFlow, time::Duration};

use alloy::primitives::{keccak256};

use crate::ic_promise::{delay, spawn};

/*
TODO:
- then_async()
- reset_instruction_counter()?
- Promise.all()
- Support cleanup? Maybe not needed at all if we don't store anything at all. References will clean up.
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


    ic_cdk::println!("[canister method] exit");
    12
}



mod ic_promise {
    use core::panic;
    use std::{cell::RefCell, rc::Rc, time::Duration};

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
        // TODO: Add onPanic handler that returns Result<> to either catch or propagate errors.
        pub fn then<U: Clone + 'static>(self, f: impl FnOnce(T) -> U + 'static) -> Promise<U> {
            // TODO: I'm sure there is a more elegant way to do this cloning.
            let next1 = Rc::new(RefCell::new(PromiseInner::<U>::new()));
            let next2 = next1.clone();
            let next3 = next1.clone();
            let resolve = move |val: T| next2.borrow_mut().resolve(f(val));
            let reject = move |err: String| next3.borrow_mut().reject(err);
            
            let state = self.0.borrow().state.clone();  // Drop the borrow after reading state
            match state {
                PromiseState::Pending => {
                    self.0.borrow_mut().on_success.push(Box::new(resolve));
                    self.0.borrow_mut().on_panic.push(Box::new(reject));
                }
                PromiseState::Fulfilled => {
                    let value = self.0.borrow().value.clone().unwrap();
                    resolve(value);
                }
                PromiseState::Rejected => {
                    let error = self.0.borrow().error.clone().unwrap();
                    reject(error);
                }
            }
            Promise(next1)
        }

        /// Variant of `then` where the handler returns another Promise that is flattened.
        pub fn then_promise<U: Clone + 'static>(self, f: impl FnOnce(T) -> Promise<U> + 'static) -> Promise<U> {
            let next = Promise::<U>::new();
            let next_clone = next.clone();
            self.then(move |val| {
                // TODO: Propagate rejections.
                f(val).then(move |u| next_clone.0.borrow_mut().resolve(u))
            });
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
