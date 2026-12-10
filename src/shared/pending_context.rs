//! フック間で受け渡す「次の LLM 呼び出しに差し込む文脈」の待ち行列。
use crate::shared::schemes::{ContextCursor, PendingContext};
use crate::shared::state::StateStore;

const QUEUE: &str = "pending-context";
const CURSOR: &str = "pending-context-cursor";

pub fn queue(store: &StateStore, session_id: &str, message: &str) {
    if let Ok(items) = store.read::<PendingContext>(QUEUE) {
        let id = items.iter().map(|item| item.id).max().unwrap_or(0) + 1;
        let _ = store.append(
            QUEUE,
            &PendingContext {
                context: Some(message.to_owned()),
                id,
                session_id: session_id.to_owned(),
            },
        );
    }
}

/// 未配信の文脈を連結して返し、配信済み位置を記録する。
pub fn drain(store: &StateStore, session_id: &str) -> Option<String> {
    if session_id.is_empty() {
        return None;
    }
    let items = store.read::<PendingContext>(QUEUE).ok()?;
    let cursor = store
        .read::<ContextCursor>(CURSOR)
        .ok()?
        .iter()
        .filter(|item| item.session_id == session_id)
        .map(|item| item.id)
        .max()
        .unwrap_or(0);
    let pending: Vec<&PendingContext> = items
        .iter()
        .filter(|item| item.session_id == session_id && item.id > cursor)
        .collect();
    let id = pending.iter().map(|item| item.id).max()?;
    let context = pending
        .iter()
        .filter_map(|item| item.context.as_deref())
        .collect::<Vec<_>>()
        .join("\n");
    let _ = store.append(
        CURSOR,
        &ContextCursor {
            id,
            session_id: session_id.to_owned(),
        },
    );
    (!context.is_empty()).then_some(context)
}
