//! Action and window dispatch for `eqoa.actions` and `eqoa.windows`.
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientAction {
    Assist,
    OpenSummary,
    OpenMap,
}

thread_local! {
    static ACTION_QUEUE: RefCell<VecDeque<ClientAction>> = const { RefCell::new(VecDeque::new()) };
}

pub fn queue_assist() -> bool {
    ACTION_QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.len() < 16 {
            q.push_back(ClientAction::Assist);
            true
        } else {
            false
        }
    })
}

pub fn queue_open_summary() -> bool {
    ACTION_QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.len() < 16 {
            q.push_back(ClientAction::OpenSummary);
            true
        } else {
            false
        }
    })
}

pub fn queue_open_map() -> bool {
    ACTION_QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.len() < 16 {
            q.push_back(ClientAction::OpenMap);
            true
        } else {
            false
        }
    })
}

pub fn drain_actions() -> Vec<ClientAction> {
    ACTION_QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        q.drain(..).collect()
    })
}

pub fn clear_actions() {
    ACTION_QUEUE.with(|q| q.borrow_mut().clear());
}

pub struct ActionRequests {
    pub assist: bool,
    pub summary: bool,
    pub map: bool,
}

pub fn request_assist() {
    queue_assist();
}

pub fn request_summary() {
    queue_open_summary();
}

pub fn take_action_requests() -> ActionRequests {
    let mut assist = false;
    let mut summary = false;
    let mut map = false;
    for a in drain_actions() {
        match a {
            ClientAction::Assist => assist = true,
            ClientAction::OpenSummary => summary = true,
            ClientAction::OpenMap => map = true,
        }
    }
    ActionRequests {
        assist,
        summary,
        map,
    }
}
