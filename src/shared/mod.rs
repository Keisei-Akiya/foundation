pub mod hook_ids;
pub mod pending_context;
pub mod schemes;
#[allow(dead_code)] // Public API for forthcoming stateful hooks; current hooks retain legacy paths.
pub mod state;
pub mod stdin;
pub mod stdout;
