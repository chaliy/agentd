//! Due lease discovery from the shard leader's authoritative state.

use std::sync::Arc;

use agentskit_contracts::runtime::LeasedResource;
use agentskit_contracts::typed_id::SessionId;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use crate::node::Node;

pub(super) async fn due(
    State(node): State<Arc<Node>>,
) -> Result<Json<Vec<(SessionId, LeasedResource)>>, (StatusCode, &'static str)> {
    if !node.is_leader() {
        return Err((StatusCode::MISDIRECTED_REQUEST, "not the leader"));
    }
    let now = agentskit_contracts::rt::utc_now();
    let state = node.shared.state.read();
    Ok(Json(crate::lease_sweep::due(&state, now)))
}
