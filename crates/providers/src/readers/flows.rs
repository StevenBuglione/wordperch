use super::begun::Flow;
use super::{Noted, ReaderProviders, lock};

impl ReaderProviders {
    pub(super) fn prune(&self) {
        let time = (self.now)();
        self.let_go_where(|flow| flow.expires <= time);
        lock(&self.open.handoffs).retain(|_, h| h.expires > time);
    }

    pub(super) fn cancel_flows_of(&self, reader: &str) {
        self.let_go_where(|flow| flow.owner == reader);
    }

    fn let_go_where(&self, over: impl Fn(&Flow) -> bool) {
        let gone: Vec<Flow> = {
            let mut flows = lock(&self.open.flows);
            let ids: Vec<String> = flows
                .iter()
                .filter(|(_, flow)| over(flow))
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| flows.remove(id)).collect()
        };
        for flow in &gone {
            self.let_go(flow);
        }
    }

    fn let_go(&self, flow: &Flow) {
        if flow.sign_in.finished() == Some(true) {
            self.signed_in(&flow.owner);
        }
        flow.sign_in.cancel();
    }

    fn signed_in(&self, reader: &str) {
        self.accepted(reader);
        self.note(reader, Noted::SignedIn);
        if let Err(problem) = self.no_longer_held(reader) {
            tracing::warn!(provider = self.id(), %problem, "an earlier sign-out could not be cleared");
        }
    }

    pub fn progress(&self, reader: &str, flow: &str) -> &'static str {
        let mut flows = lock(&self.open.flows);
        let Some(held) = flows.get(flow).filter(|f| f.owner == reader) else {
            return "cancelled";
        };
        let ended = if held.expires <= (self.now)() {
            "expired"
        } else {
            match held.sign_in.finished() {
                None => return "waiting",
                Some(true) => "connected",
                Some(false) => "refused",
            }
        };
        let gone = flows.remove(flow);
        drop(flows);
        self.over(flow, ended);
        match (ended, gone) {
            ("connected", _) => self.signed_in(reader),
            ("expired", Some(gone)) => self.let_go(&gone),
            _ => {}
        }
        ended
    }

    pub fn cancel_sign_in(&self, reader: &str, flow: &str) {
        let gone = {
            let mut flows = lock(&self.open.flows);
            if flows.get(flow).is_some_and(|f| f.owner == reader) {
                flows.remove(flow)
            } else {
                None
            }
        };
        if let Some(gone) = gone {
            self.over(flow, "cancelled");
            self.let_go(&gone);
        }
    }
}
