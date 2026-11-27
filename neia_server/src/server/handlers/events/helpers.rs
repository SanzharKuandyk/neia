use neia_shared::server::DeltaData;
use neia_shared::server::delta::Delta;

/// Append a serialized delta.
pub fn push_delta<D: Delta>(deltas: &mut Vec<DeltaData>, delta: D) {
    if let Ok(delta_data) = DeltaData::from_delta(&delta) {
        deltas.push(delta_data);
    }
}
