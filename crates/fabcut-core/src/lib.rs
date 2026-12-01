//! Moteur FabCut : pur (aucune IO, aucun réseau, aucune dépendance
//! d'interface) et déterministe. Millimètres et degrés ; repère de la
//! machine : origine en bas à gauche du plateau, Y vers le haut.

pub mod arcs;
pub mod clean;
pub mod cut;
pub mod drawing;
mod dxf;
pub mod geom;
pub mod gpgl;
pub mod import;
pub mod machine;
pub mod place;
mod svg;
pub mod toolpath;
pub mod units;

pub use cut::{default_params, presets_for, CutError, CutParams, MaterialPreset, OffsetMode};
pub use gpgl::{encode, encode_test_cut, test_cut_toolpath, AxisMapping, GpglOutput};
pub use import::{import, ImportError, Report};
pub use machine::{
    default_machine, find_machine, machine_with_defaults, resolve_bed, BedConfig, Capabilities,
    Dialect, FeedEdge, IntRange, Machine, MachineError, MachineSpec, MediaSpec, UsbId, MACHINES,
    USB_PID_CAMEO3, USB_VID_GRAPHTEC,
};
pub use toolpath::{
    generate as generate_toolpath, CutPath, Toolpath, ToolpathError, ToolpathStats,
    ToolpathWarning, TravelMove, TOOLPATH_TOL,
};
pub use units::{Source, Unit};

/// Version du moteur (celle du workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
