//! What every other crate shares: types, traits, limits, the size check and the app's own store.
//! Frozen while the lanes of PLAN.md 10.3 run: a needed change needs agreement first.

mod ai;
mod database;
mod knowledge;
mod limits;
mod size;
mod store;

pub use ai::*;
pub use database::*;
pub use knowledge::*;
pub use limits::*;
pub use size::*;
pub use store::Store;

/// The store's SQL library, so that every crate uses the one version.
pub use rusqlite;

use std::future::Future;
use std::pin::Pin;

/// What the async methods of the traits return, so that they can be used as `dyn`.
/// Cancelling is dropping the future: an implementation must then free whatever it holds on a server.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
