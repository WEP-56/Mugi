// Adapted from Ternlet 3ca7e96, MIT, see docs/LICENSE-ternlet.txt.
//! Session writes can arrive in bursts (tab switch, redirect, title change).
//! Keep a single pending snapshot, publish atomically in order and drain on
//! shutdown. Windows may temporarily deny replacement of an open JSON file.
use crate::workspace::Workspace as SavedSession;
use std::io;
use std::sync::{Arc, Mutex, mpsc as queue};
use std::thread;
use std::time::Duration;

#[derive(Default)]
struct Pending(Mutex<Option<SavedSession>>);
impl Pending {
    fn take(&self) -> Option<SavedSession> {
        self.0.lock().unwrap().take()
    }
    fn put(&self, value: SavedSession) {
        self.0.lock().unwrap().replace(value);
    }
}

pub struct Worker {
    pending: Arc<Pending>,
    wake: queue::SyncSender<()>,
    thread: thread::JoinHandle<()>,
}
impl Worker {
    pub fn start(
        mut write: impl FnMut(&SavedSession) -> anyhow::Result<()> + Send + 'static,
        status: async_channel::Sender<bool>,
    ) -> io::Result<Self> {
        let (wake, rx) = queue::sync_channel(1);
        let pending = Arc::new(Pending::default());
        let next = pending.clone();
        let thread = thread::Builder::new()
            .name("mugi-session".into())
            .spawn(move || {

                let mut failed = false;
                while rx.recv().is_ok() {
                    let Some(mut value) = next.take() else {
                        continue;
                    };
                    let mut result = write(&value);
                    for delay in [12, 35, 100, 250, 450] {
                        // Antivirus, backup clients and readers without delete
                        // sharing can temporarily hold the previous destination.
                        if !matches!(&result,Err(e) if matches!(e.downcast_ref::<io::Error>().and_then(io::Error::raw_os_error),Some(5|32|33))) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(delay));
                        if let Some(newer) = next.take() {
                            value = newer;
                        }
                        result = write(&value);
                    }
                    if let Err(error) = &result {
                        tracing::warn!(%error,"Could not save tab session");
                    }
                    if failed != result.is_err() {
                        failed = !failed;
                        let _ = status.try_send(failed);
                    }
                }
            })?;
        Ok(Self {
            pending,
            wake,
            thread,
        })
    }
    pub fn save(&self, value: SavedSession) {
        self.pending.put(value);
        // A full channel already guarantees a wake for the latest snapshot.
        let _ = self.wake.try_send(());
    }
    pub fn finish(self) {
        drop(self.wake);
        if self.thread.join().is_err() {
            tracing::warn!("Session writer stopped unexpectedly");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutdown_flushes_latest_snapshot() {
        let (tx, _) = async_channel::unbounded();
        let out = Arc::new(Mutex::new(0));
        let saved = out.clone();
        let writer = Worker::start(
            move |w| {
                *saved.lock().unwrap() = w.next_seq;
                Ok(())
            },
            tx,
        )
        .unwrap();
        let mut w = SavedSession::initial();
        for i in 1..=100 {
            w.next_seq = i;
            writer.save(w.clone());
        }
        writer.finish();
        assert_eq!(*out.lock().unwrap(), 100);
    }
}
