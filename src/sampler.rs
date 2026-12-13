//! Reads all sensors on its own thread while the window is open, so slow BIOS
//! calls never hold up clicks or painting.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::bios::Bios;
use crate::monitor::Monitor;
use crate::readings::Snapshot;

/// Posted to the window when a new snapshot is waiting.
pub const WM_SAMPLE: u32 = WM_APP + 10;
const PERIOD: Duration = Duration::from_secs(2);

/// Dropping it stops the thread after its current sample.
pub struct Sampler {
    snapshots: Receiver<Snapshot>,
    _stop: Sender<()>,
}

impl Sampler {
    pub fn start(window: HWND) -> Sampler {
        let (send, snapshots) = mpsc::channel();
        let (stop, stopped) = mpsc::channel::<()>();
        // A window handle is just a number to another thread.
        let window = window.0 as isize;
        thread::spawn(move || {
            // Without a BIOS connection the window keeps showing dashes; the
            // main connection would already have reported the problem.
            let Ok(bios) = Bios::connect() else { return };
            let mut monitor = Monitor::new(&bios);
            loop {
                monitor.sample(&bios);
                if send.send(monitor.snapshot()).is_err() {
                    return;
                }
                let target = HWND(window as *mut _);
                // Fails only if the window is gone; the stop signal follows.
                let _ = unsafe { PostMessageW(Some(target), WM_SAMPLE, WPARAM(0), LPARAM(0)) };
                if stopped.recv_timeout(PERIOD) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Sampler {
            snapshots,
            _stop: stop,
        }
    }

    pub fn latest(&self) -> Option<Snapshot> {
        self.snapshots.try_iter().last()
    }
}
