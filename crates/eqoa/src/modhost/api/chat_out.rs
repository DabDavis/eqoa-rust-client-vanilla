//! The outgoing chat queue `eqoa.actions` sends through: the line's capability, the queue and its cancellation. (The
//! legacy chat adapter and the chat snapshot left with the legacy layer, .)

use std::cell::RefCell;

thread_local! {
    static OUTGOING_CHAT: RefCell<Vec<(Option<u64>, String, Option<crate::modhost::api::DiagnosticSink>)>> = const { RefCell::new(Vec::new()) };
}

pub(in crate::modhost) fn line_capability(line: &str) -> &'static str {
    if line.starts_with('/') {
        "eqoa.actions.command"
    } else {
        "eqoa.actions.chat"
    }
}

pub(crate) fn queue_outgoing_chat(msg: String) {
    queue_owned(None, msg, None);
}
pub(crate) fn queue_owned(
    owner: Option<u64>,
    msg: String,
    diagnostics: Option<crate::modhost::api::DiagnosticSink>,
) -> bool {
    if report_route(&msg) {
        return false;
    }
    OUTGOING_CHAT.with(|q| {
        let mut q = q.borrow_mut();
        if q.len() >= 32 {
            return false;
        }
        q.push((owner, msg, diagnostics));
        true
    })
}
pub(crate) fn cancel_vm(vm: u64) {
    OUTGOING_CHAT.with(|q| q.borrow_mut().retain(|(owner, _, _)| *owner != Some(vm)));
}
pub(crate) fn report_route(text: &str) -> bool {
    crate::modhost::ui::gesture::is_forbidden_report_text(text)
}

pub(crate) fn take_outgoing_chat() -> Vec<String> {
    OUTGOING_CHAT.with(|q| {
        std::mem::take(&mut *q.borrow_mut())
            .into_iter()
            .map(|(_, line, _)| line)
            .collect()
    })
}

pub(crate) fn cancel_outgoing_chat(reason: &str) {
    OUTGOING_CHAT.with(|q| {
        for (_, _, sink) in q.borrow_mut().drain(..) {
            if let Some(sink) = sink {
                sink.record("chat.SendChatText", "cancelled", reason);
            }
        }
    });
}

/// How many lines wait in the queue (tests only).
#[cfg(test)]
pub(crate) fn pending_for_test() -> usize {
    OUTGOING_CHAT.with(|q| q.borrow().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The queue `eqoa.actions` sends chat through is owned per VM, bounded at 32 lines, and a VM's lines are dropped
    /// when it is cancelled (this was tested through the legacy chat adapter until the layer left).
    /// Control: the other VM's line survives, and the 33rd line is refused.
    #[test]
    fn the_outgoing_chat_queue_is_owned_bounded_and_cancelled_per_vm() {
        take_outgoing_chat();
        assert!(queue_owned(Some(1), "a".into(), None));
        assert!(queue_owned(Some(2), "b".into(), None));
        cancel_vm(1);
        assert_eq!(take_outgoing_chat(), vec!["b"]);
        for i in 0..32 {
            assert!(queue_owned(Some(2), format!("queued {i}"), None), "line {i}");
        }
        assert!(!queue_owned(Some(2), "overflow".into(), None), "the 33rd line is refused");
        assert_eq!(pending_for_test(), 32);
        cancel_vm(2);
        assert!(take_outgoing_chat().is_empty());
    }
}
