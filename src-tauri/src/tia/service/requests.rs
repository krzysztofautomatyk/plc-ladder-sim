//! What a client asks for and the user decides.

use super::*;

impl TiaService {
    pub(super) fn turn(&self) -> Outcome<parking_lot::MutexGuard<'_, ()>> {
        let turn = self.busy.try_lock();
        turn.ok_or_else(|| TiaError::new("BUSY", "another transfer is running"))
    }

    // -- requests of AI clients ------------------------------------------------

    pub fn ask(
        &self,
        client: &str,
        direction: Direction,
        target: CpuRef,
        title: String,
        summary: String,
    ) -> String {
        let mut requests = self.requests.lock();
        for old in requests.list.iter_mut() {
            if old.client == client && old.state == RequestState::Pending {
                old.state = RequestState::Superseded;
            }
        }
        requests.count += 1;
        let id = format!("T{}", requests.count);
        requests.list.push_front(Request {
            id: id.clone(),
            client: client.to_string(),
            at: Stamp::now().to_rfc3339(),
            direction,
            target,
            title,
            summary,
            state: RequestState::Pending,
            note: String::new(),
        });
        // For each client, so that nobody pushes out what another one asks.
        let mut kept = 0;
        requests.list.retain(|r| {
            kept += usize::from(r.client == client);
            r.client != client || kept <= KEPT_REQUESTS
        });
        id
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().list.iter().cloned().collect()
    }

    pub fn request(&self, client: &str, id: &str) -> Option<Request> {
        let requests = self.requests.lock();
        let mut all = requests.list.iter();
        all.find(|r| r.id == id && r.client == client).cloned()
    }

    pub fn decide(&self, id: &str, done: bool, note: &str) -> Result<(), String> {
        let mut requests = self.requests.lock();
        let waiting = |r: &&mut Request| r.id == id && r.state == RequestState::Pending;
        let found = requests.list.iter_mut().find(waiting);
        let found = found.ok_or("this request no longer waits for a decision")?;
        found.state = if done {
            RequestState::Done
        } else {
            RequestState::Rejected
        };
        found.note = note.chars().filter(|c| !c.is_control()).take(500).collect();
        Ok(())
    }
}
