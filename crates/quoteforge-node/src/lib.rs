//! Composition root: wires adapters to the core, exposes the GraphQL + ops
//! HTTP surface, and runs the local simulator. This is the only crate that
//! knows about every other crate.
#![forbid(unsafe_code)]

pub mod config;
pub mod run;
pub mod startup;
pub mod telemetry;

pub use config::{Cli, Command, ServeArgs, SimulateArgs};
pub use run::run;
pub use startup::{build_app, build_context, run_server, AppComponents};
