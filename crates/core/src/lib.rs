//! # vernadisk-core
//!
//! El motor de Vernadisk: analiza el disco, propone qué limpiar y limpia con
//! un guardián de seguridad que revisa cada ruta antes de tocarla.
//!
//! - [`scan::run`] analiza (nunca borra).
//! - [`clean::clean`] limpia lo que la persona eligió de un análisis.
//! - [`recipes`] carga recetas `.toml` (incluidas y de la comunidad).
//! - [`disks`] lee discos, volúmenes y particiones.

pub mod clean;
pub mod config;
pub mod disks;
pub mod health;
pub mod model;
pub mod permissions;
pub mod platform;
pub mod recipes;
pub mod removable;
pub mod safety;
pub mod scan;
pub mod store;

pub use config::Config;
pub use model::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
