//! Pretty JSON export and reload helpers for traces and snapshots.

use std::fs;
use std::path::Path;

use thiserror::Error;

use crate::observer::{BoardSnapshot, SimulationTrace};

#[derive(Error, Debug)]
pub enum ExportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn ensure_parent_dir(path: &Path) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

/// Writes a full [`SimulationTrace`] as pretty-printed JSON.
pub fn write_trace_json(path: &Path, trace: &SimulationTrace) -> Result<(), ExportError> {
    ensure_parent_dir(path)?;
    let data = serde_json::to_vec_pretty(trace)?;
    fs::write(path, data)?;
    Ok(())
}

/// Reads a [`SimulationTrace`] from JSON.
pub fn read_trace_json(path: &Path) -> Result<SimulationTrace, ExportError> {
    let data = fs::read(path)?;
    Ok(serde_json::from_slice(&data)?)
}

/// Writes a single [`BoardSnapshot`] as pretty-printed JSON.
pub fn write_snapshot_json(path: &Path, snapshot: &BoardSnapshot) -> Result<(), ExportError> {
    ensure_parent_dir(path)?;
    let data = serde_json::to_vec_pretty(snapshot)?;
    fs::write(path, data)?;
    Ok(())
}
