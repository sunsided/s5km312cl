//! Async driver on `embedded-hal-async`.
//!
//! Mirrors the blocking [`S5km312cl`](crate::S5km312cl) on
//! [`AsyncInterface`](crate::AsyncInterface): both are generated from the same source.

crate::driver::define_driver!(crate::AsyncInterface, [async], [.await]);
