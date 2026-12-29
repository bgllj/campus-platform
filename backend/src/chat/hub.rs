use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

// Only wakeups and opaque IDs enter the queue. The socket fetches authorized rows on demand.
#[derive(Clone, Copy)]
pub(super) enum Wake {
    Message(Uuid, i64),
    Refresh,
    Hidden(Uuid),
    Session,
}
struct Slot {
    user: i64,
    teams: HashSet<Uuid>,
    queue: mpsc::Sender<Wake>,
}
#[derive(Default, Clone)]
pub(crate) struct Hub(Arc<Mutex<HashMap<Uuid, Slot>>>);
pub(super) struct Lease {
    owner: Hub,
    id: Uuid,
    pub rx: mpsc::Receiver<Wake>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Ok(mut slots) = self.owner.0.lock() {
            slots.remove(&self.id);
        }
    }
}
impl Lease {
    pub fn follow_team(&self, team: Uuid) {
        if let Ok(mut slots) = self.owner.0.lock()
            && let Some(s) = slots.get_mut(&self.id)
        {
            s.teams.insert(team);
        }
    }
    pub fn follow(&self, ids: HashSet<Uuid>) {
        if let Ok(mut slots) = self.owner.0.lock()
            && let Some(s) = slots.get_mut(&self.id)
        {
            s.teams = ids;
        }
    }
}
impl Hub {
    pub(super) fn acquire(&self, user: i64) -> Result<Lease> {
        let mut slots = self.0.lock().map_err(|_| Unavailable)?;
        if slots.len() >= 256 || slots.values().filter(|s| s.user == user).count() >= 3 {
            return Err(RateLimited);
        }
        let id = Uuid::new_v4();
        let (queue, rx) = mpsc::channel(64);
        slots.insert(
            id,
            Slot {
                user,
                teams: HashSet::new(),
                queue,
            },
        );
        Ok(Lease {
            owner: self.clone(),
            id,
            rx,
        })
    }
    fn wake(&self, select: impl Fn(&Slot) -> bool, signal: Wake) {
        if let Ok(mut slots) = self.0.lock() {
            // On overflow drop the sender; the receiver discards the entire backlog.
            slots.retain(|_, slot| !select(slot) || slot.queue.try_send(signal).is_ok());
        }
    }
    pub fn hidden(&self, team: Uuid, room: Uuid) {
        self.wake(|s| s.teams.contains(&team), Wake::Hidden(room));
    }
    pub fn team(&self, id: Uuid) {
        self.wake(|s| s.teams.contains(&id), Wake::Refresh);
    }
    pub fn notice(&self, user: i64) {
        self.wake(|s| s.user == user, Wake::Refresh);
    }
    pub fn session(&self, user: i64) {
        self.wake(|s| s.user == user, Wake::Session);
    }
    pub(super) fn sent(&self, team: Uuid, room: Uuid, seq: i64) {
        self.wake(|s| s.teams.contains(&team), Wake::Message(room, seq));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn capacity_and_slow_listener_are_isolated() -> Result<()> {
        let hub = Hub::default();
        let one = hub.acquire(1)?;
        let two = hub.acquire(1)?;
        let three = hub.acquire(1)?;
        assert!(matches!(hub.acquire(1), Err(RateLimited)));
        let team = Uuid::new_v4();
        one.follow([team].into());
        for _ in 0..65 {
            hub.team(team);
        }
        assert!(one.rx.is_closed() && !two.rx.is_closed() && !three.rx.is_closed());
        assert!(hub.acquire(1).is_ok());
        Ok(())
    }
}
