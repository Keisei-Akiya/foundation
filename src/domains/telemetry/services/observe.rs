use std::path::PathBuf;

use crate::domains::telemetry::core::observation::safe_tool_name;
use crate::domains::telemetry::repositories::{append_observation, observer_enabled};
use crate::domains::telemetry::schemes::Observation;
use crate::shared::schemes::HookPayload;

pub fn run(payload: &HookPayload) {
    // Match the upstream observer's explicit observer.enabled gate and disabled marker.
    let Some(home) = std::env::var_os("HERMES_HOME").map(PathBuf::from) else {
        return;
    };
    if !observer_enabled(&home) {
        return;
    }
    let Some(tool_name) = payload.tool_name.as_deref().and_then(safe_tool_name) else {
        return;
    };
    append_observation(
        &home,
        &Observation {
            event: "pre:observe:continuous-learning",
            tool_name,
        },
    );
}
