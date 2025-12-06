# ic-threads

**Status: There is a working prototype in demo/src/demo_backend/. Just need to add async overloads and
do lots of cleanups. Maybe rename it to ic-background-tasks?**

Async programming on the Internet Computer comes with various restrictions. From the ic-cdk-exeuctor documentation:

//! The default [`spawn`] function will ensure a task does not outlive the canister method it was spawned in. If
//! the method ends, and the task has `await`s that are not completed yet, it will trap. The method's lifetime lasts until
//! it stops making inter-canister calls. What this means is that any await in a task created with `spawn` should be,
//! or be driven by, an inter-canister call. If you instead await something dependent on a
//! different canister method, or a timer, or similar, it is likely to trap.

There is 40 billion instruction limit per canister call.

This library aims to make it easy and safe to work with long-running tasks that
use timers or run more or than 40 billion instructions by offering VirtualThreads
based on cooperative multi-tasking. It automatically migrates execution to a new
cansiter method managed by ic-timers whenever needed.
