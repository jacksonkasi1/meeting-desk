//! One thread per device: keeps its microphone open and reopens it after a
//! failure, for as long as the capture lives.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

use md_types::Result;

use super::{
    device::Device,
    mic::{MicInfo, Microphone, OpenMic},
};

/// A stream that lasted this long was healthy, so the next retry is quick.
const HEALTHY: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy)]
pub struct Backoff {
    pub first: Duration,
    pub longest: Duration,
}

pub enum Control {
    /// The stream of this opening failed.
    Failed(u64),
    Stop,
}

pub struct Supervisor {
    mic: Box<dyn Microphone>,
    tx: Sender<Control>,
    opening: u64,
}

impl Supervisor {
    pub fn new(mic: Box<dyn Microphone>, tx: Sender<Control>) -> Self {
        Self {
            mic,
            tx,
            opening: 0,
        }
    }

    pub fn open(&mut self) -> Result<(Box<dyn OpenMic>, MicInfo)> {
        self.opening += 1;
        let (tx, opening) = (self.tx.clone(), self.opening);
        let open = self.mic.open(Box::new(move |error| {
            log::warn!("a microphone failed: {:?}", error.code);
            let _ = tx.send(Control::Failed(opening));
        }))?;
        let info = open.info();
        Ok((open, info))
    }

    /// `lost` collects frames the recorder dropped before delivery.
    pub fn run(
        mut self,
        device: &Arc<Device>,
        mut open: Box<dyn OpenMic>,
        rx: &Receiver<Control>,
        backoff: Backoff,
        lost: &AtomicU64,
    ) {
        let mut delay = backoff.first;
        loop {
            let since = Instant::now();
            // The sender lives in `self`, so `recv` only fails on a bug.
            let stop = loop {
                match rx.recv() {
                    Ok(Control::Failed(opening)) if opening == self.opening => break false,
                    Ok(Control::Failed(_)) => {}
                    Ok(Control::Stop) | Err(_) => break true,
                }
            };
            lost.fetch_add(open.finish(), Ordering::Relaxed);
            // After `finish`, which may deliver a tail that marks it connected.
            device.disconnected();
            if stop {
                return;
            }
            if since.elapsed() >= HEALTHY {
                delay = backoff.first;
            }

            open = loop {
                match rx.recv_timeout(delay) {
                    Ok(Control::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Control::Failed(_)) => continue,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                delay = (delay * 2).min(backoff.longest);
                let reopened = self.open().and_then(|(mut open, _)| {
                    open.start(device.sink())?;
                    Ok(open)
                });
                match reopened {
                    Ok(open) => {
                        log::info!("a microphone reconnected");
                        break open;
                    }
                    Err(error) => log::debug!("reconnecting failed: {:?}", error.code),
                }
            };
        }
    }
}
