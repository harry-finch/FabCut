//! Moteur FabCut : pur (aucune IO, aucun réseau, aucune dépendance
//! d'interface) et déterministe. Millimètres et degrés ; repère de la
//! machine : origine en bas à gauche du plateau, Y vers le haut.

pub mod arcs;
pub mod clean;
pub mod drawing;
mod dxf;
pub mod geom;
pub mod import;
pub mod machine;
pub mod place;
mod svg;
pub mod units;

pub use import::{import, ImportError, Report};
pub use machine::{Machine, DEFAULT_BED};
pub use units::{Source, Unit};

/// Version du moteur (celle du workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
