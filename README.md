# ic-threads

Asynchronous programming on the Internet Computer comes with some restrictions for long running tasks:
- 40 billion instruction limit per canister call
- Time limit for each canister call (ingress_expiry) [TODO: verify]
- ic_cdk::spawn requires Futures to complete within the same canister call

This library aims to make it easier to work around those limitations by spawning new canister
calls using ic-timers as needed.
