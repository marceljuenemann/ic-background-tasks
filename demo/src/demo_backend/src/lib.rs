use alloy::primitives::{keccak256};

#[ic_cdk::update]
fn traditional(n: u64) -> u64 {
    for i in 0..n {
        expensive_call();
    }
    ic_cdk::println!("Completed {} expensive calls", n);
    ic_cdk::println!("Performance coutner: {}", ic_cdk::api::performance_counter(0));
    n
}


/// Takes about one billion instructions to complete.
fn expensive_call() {
    for _ in 0..100_000 {
        keccak256(b"ic-threads-demo");
    }
}

// Enable Candid export
ic_cdk::export_candid!();
