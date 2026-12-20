#![cfg_attr(not(test), no_std)]
#![allow(static_mut_refs)]

pub mod layout;
pub mod model;
pub mod protocol;
pub mod text;

#[cfg(feature = "device")]
mod app;
#[cfg(feature = "device")]
mod native;
#[cfg(feature = "device")]
mod ui;
