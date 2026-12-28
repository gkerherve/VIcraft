//! VIcraft's engine. A program is a graph of nodes and wires (`model`). It is
//! checked, its types worked out (`types`) and turned into ordered steps over
//! numbered slots (`compile`), then run on its own threads (`run`). `api` is
//! what the interface calls.
pub mod api;
pub mod board;
pub mod camera;
pub mod hosts;
pub mod clusters;
pub mod compile;
pub mod expand;
pub mod file;
pub mod files;
pub mod xlsx;
pub mod plots;
pub mod daq;
pub mod dsp;
pub mod filters;
pub mod fit;
pub mod formula;
pub mod image;
mod jpeg;
mod letters;
pub mod linear;
pub mod maths;
pub mod mcp;
mod md5;
pub mod model;
pub mod ops;
pub mod outside;
pub mod panel;
pub mod looks;
pub mod lvproj;
pub mod project;
pub mod run;
pub mod script;
pub mod seek;
pub mod serial;
pub mod tdms;
pub mod texts;
pub mod signal;
pub mod special;
pub mod types;
pub mod value;
pub mod vamas;
pub mod vi;
pub mod vision;
mod vi_formula;
pub mod vi_write;
