//! Native Dishonored 2 save document and lifecycle boundaries.
//!
//! This subsystem owns save bytes and validated documents only. Gameplay owners
//! provide state bridges; no parallel runtime registry or resource cache lives
//! here.
pub mod coordinator;
pub mod document;
pub mod format;
mod operation;
pub mod state;
