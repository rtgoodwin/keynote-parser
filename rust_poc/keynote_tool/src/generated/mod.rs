//! Generated protobuf types for Keynote 14.5

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsp;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsd;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tswp;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tst;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tss;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsk;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsa;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsce;   // Calculation engine (needed by tst)

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsck;   // Chart core (needed by others)

// SOS variants
#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsdsos;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tswpsos;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tstsos;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsssos;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tsasos;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod tscksos;

// Stub for tsch (charts) - minimal types needed by kn.rs
#[allow(warnings)]
pub mod tsch {
    #[derive(Clone, PartialEq, ::prost::Message)]
    pub struct ChartUiState {}
}

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod kn;

#[allow(clippy::all)]
#[allow(warnings)]
#[allow(unused)]
pub mod knsos;
