//! Frozen core document model and cross-subsystem contracts for Tambour.
//!
//! Coordinates are in millimeters (`f64`), centered at the hoop origin `(0.0, 0.0)`,
//! with `+X` pointing right and `+Y` pointing up.

pub mod contracts;
pub mod document;
pub mod geom;
pub mod palette;
pub mod plan;

pub use contracts::*;
pub use document::*;
pub use geom::*;
pub use palette::*;
pub use plan::*;
