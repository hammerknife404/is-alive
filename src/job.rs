//! Background worker with a message channel back to the UI thread.

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub struct Tx<T> {
    tx: Sender<T>,
    ctx: egui::Context,
    cancel: Arc<AtomicBool>,
}

impl<T> Tx<T> {
    pub fn send(&self, v: T) {
        let _ = self.tx.send(v);
        self.ctx.request_repaint();
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }

    /// Sleep in short slices so Stop stays responsive.
    pub fn sleep(&self, d: Duration) {
        let end = Instant::now() + d;
        while !self.cancelled() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(50)));
        }
    }
}

impl<T> Drop for Tx<T> {
    fn drop(&mut self) {
        self.ctx.request_repaint();
    }
}

/// Every job's stop flag, while anyone holds it: `stop_all` sets them.
static LIVE: Mutex<Vec<Weak<AtomicBool>>> = Mutex::new(Vec::new());

/// Stop every job under way, as each one's Stop would: a site switch or a
/// close the user asked to stop them for. Each ends as stopped runs do (a
/// run logs what it had), in its own time.
pub fn stop_all() {
    stop_every(&LIVE);
}

/// Set every flag in `list` still held by someone; forget the rest.
fn stop_every(list: &Mutex<Vec<Weak<AtomicBool>>>) {
    if let Ok(mut live) = list.lock() {
        live.retain(|w| {
            w.upgrade()
                .map(|f| f.store(true, Ordering::Relaxed))
                .is_some()
        });
    }
}

pub struct Job<T> {
    rx: Receiver<T>,
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

impl<T: Send + 'static> Job<T> {
    pub fn spawn(ctx: &egui::Context, f: impl FnOnce(Tx<T>) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut live) = LIVE.lock() {
            live.retain(|w| w.strong_count() > 0);
            live.push(Arc::downgrade(&cancel));
        }
        let tx = Tx {
            tx,
            ctx: ctx.clone(),
            cancel: cancel.clone(),
        };
        let handle = std::thread::spawn(move || f(tx));
        Self { rx, cancel, handle }
    }

    pub fn drain(&self) -> impl Iterator<Item = T> + '_ {
        self.rx.try_iter()
    }

    pub fn running(&self) -> bool {
        !self.handle.is_finished()
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// A job nobody holds any more is told to stop, so replacing one never
/// leaves the old thread probing the network with no one listening.
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Poll an optional job: feed messages to `on_msg`, drop it once finished.
/// Returns true while the job is still running.
pub fn pump<T: Send + 'static>(job: &mut Option<Job<T>>, mut on_msg: impl FnMut(T)) -> bool {
    let Some(j) = job else { return false };
    let running = j.running();
    for m in j.drain() {
        on_msg(m);
    }
    if !running {
        *job = None;
    }
    running
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stop all reaches every job still held and forgets the finished
    /// ones. (On a list of its own: the app's would stop other tests' jobs.)
    #[test]
    fn stop_all_stops_every_job_still_held() {
        let list = Mutex::new(Vec::new());
        let a = Arc::new(AtomicBool::new(false));
        let b = Arc::new(AtomicBool::new(false));
        list.lock().unwrap().push(Arc::downgrade(&a));
        list.lock().unwrap().push(Arc::downgrade(&b));
        drop(b);
        stop_every(&list);
        assert!(a.load(Ordering::Relaxed));
        assert_eq!(list.lock().unwrap().len(), 1, "a finished job is forgotten");
    }

    /// Every job is on the app's list from the moment it starts.
    #[test]
    fn a_job_is_listed_as_it_starts() {
        let ctx = egui::Context::default();
        let job: Job<()> = Job::spawn(&ctx, |tx| {
            while !tx.cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let listed = LIVE
            .lock()
            .unwrap()
            .iter()
            .any(|w| w.upgrade().is_some_and(|f| Arc::ptr_eq(&f, &job.cancel)));
        assert!(listed);
        job.stop();
    }
}
