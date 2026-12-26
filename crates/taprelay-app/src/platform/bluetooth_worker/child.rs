use super::{
    PROGRESS_INTERVAL,
    protocol::{self, Command, Message},
};
use crate::platform::native::bluetooth::{BleHandle, Request};
use anyhow::{Result, bail};
use std::{
    io::BufReader,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use std::{
    sync::Arc,
    task::{Context, Wake, Waker},
};
use taprelay_core::{
    command::{COMMAND_TTL, CommandPhase, QueuedCommand},
    passthrough::MAX_INPUT_AGE,
    state::Snapshot,
};
use tokio::sync::watch;

pub fn run() -> Result<()> {
    let mut stdin = BufReader::new(std::io::stdin());
    let mut stdout = std::io::stdout();
    let Some(initial) = protocol::read::<Command>(&mut stdin)? else {
        return Ok(());
    };
    let Command::Init {
        profile,
        publish,
        remembered,
        selected,
    } = initial
    else {
        bail!("Bluetooth worker requires initialization");
    };
    let mut handle = BleHandle::start(remembered, profile, publish)?;
    if let Some(selected) = selected {
        handle.request(Request::Select(selected))?;
        handle.invalidate_commands();
    }
    let link = handle.input_link();
    let (tx, commands) = mpsc::sync_channel(1024);
    #[cfg(windows)]
    let worker = thread::current();
    #[cfg(windows)]
    let waker = Waker::from(Arc::new(NativeWake(worker.clone())));
    thread::Builder::new()
        .name("bluetooth-worker-reader".into())
        .spawn(move || {
            while let Ok(Some(command)) = protocol::read::<Command>(&mut stdin) {
                if tx.send(command).is_err() {
                    break;
                }
                #[cfg(windows)]
                worker.unpark();
            }
            drop(tx);
            #[cfg(windows)]
            worker.unpark();
        })?;
    let mut last_status = None;
    let mut progress_at = Instant::now();
    let mut pending = Vec::new();
    'worker: loop {
        #[cfg(target_os = "macos")]
        handle.poll();
        #[cfg(windows)]
        let idle = profile == taprelay_core::hid::Profile::MediaOnly
            && pending.is_empty()
            && !handle.state.borrow().ready;
        #[cfg(target_os = "macos")]
        let first = commands.recv_timeout(Duration::from_millis(5));
        #[cfg(windows)]
        let first = if idle {
            idle_command(&commands, &handle.state, &waker, progress_at)
        } else {
            commands.recv_timeout(Duration::from_millis(5))
        };
        let Some(batch) = command_batch(&commands, first) else {
            break;
        };
        for command in batch {
            match command {
                #[cfg(target_os = "macos")]
                Command::SetProfile(profile) => handle.set_profile(profile),
                Command::Shutdown => break 'worker,
                Command::Refresh => handle.request(Request::Refresh)?,
                Command::Pair(id) => handle.request(Request::Pair(id))?,
                Command::Invalidate => {
                    handle.invalidate_commands();
                    link.set_mapping_profile(false);
                    link.end();
                }
                Command::Arm { generation } => {
                    let accepted = generation == link.generation() && link.ready();
                    if accepted {
                        link.set_mapping_profile(true);
                    }
                    protocol::write(
                        &Message::Armed {
                            generation,
                            accepted,
                        },
                        &mut stdout,
                    )?;
                }
                Command::Input {
                    generation,
                    captured_ms,
                    event,
                    mouse_percent,
                    mouse_report_rate,
                    reverse_scroll,
                } => {
                    if generation == link.generation() && link.mapping_epoch() != 0 {
                        if let Some(age) =
                            protocol::age(captured_ms).filter(|age| *age <= MAX_INPUT_AGE)
                        {
                            link.set_mouse_percent(mouse_percent);
                            link.set_mouse_report_rate(mouse_report_rate);
                            link.set_reverse_scroll(reverse_scroll);
                            link.submit_forwarded(event, Instant::now() - age);
                        } else {
                            link.fail("Bluetooth worker input exceeded 250 ms");
                        }
                    }
                }
                Command::Media {
                    id,
                    generation,
                    captured_ms,
                    target,
                    action,
                    down,
                } => {
                    let age = protocol::age(captured_ms).filter(|age| {
                        generation == link.generation()
                            && (!down || *age <= COMMAND_TTL)
                            && pending.len() < 32
                    });
                    if let Some(age) = age {
                        let (reply, result) = tokio::sync::oneshot::channel();
                        let command = QueuedCommand {
                            action,
                            phase: if down {
                                CommandPhase::Press
                            } else {
                                CommandPhase::Release
                            },
                            target,
                            generation,
                            created: Instant::now().checked_sub(age).unwrap_or_else(Instant::now),
                        };
                        match handle.request(Request::Send(command, reply)) {
                            Ok(()) => pending.push((id, result)),
                            Err(error) => protocol::write(
                                &Message::Reply {
                                    id,
                                    result: Err(error.into()),
                                },
                                &mut stdout,
                            )?,
                        }
                    } else {
                        protocol::write(
                            &Message::Reply {
                                id,
                                result: Err(protocol::Error::Stale),
                            },
                            &mut stdout,
                        )?;
                    }
                }
                Command::Init { .. } => {
                    bail!("Duplicate Bluetooth worker initialization")
                }
            }
        }
        let mut index = 0;
        while index < pending.len() {
            let result = match pending[index].1.try_recv() {
                Ok(result) => Some(result.map_err(Into::into)),
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => Some(Err(
                    protocol::Error::Failed("Bluetooth sender stopped".into()),
                )),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                let (id, _) = pending.swap_remove(index);
                protocol::write(&Message::Reply { id, result }, &mut stdout)?;
            } else {
                index += 1;
            }
        }
        // Sampling liveness first leaves a final status readable even if the sender just closed.
        #[cfg(windows)]
        let native_stopped = handle.is_finished();
        if let Some(status) = changed_status(
            &mut last_status,
            handle.state.borrow_and_update(),
            link.generation(),
            link.ready() || link.epoch() != 0,
        ) {
            protocol::write(status, &mut stdout)?;
        }
        if let Some(error) = link.take_failure() {
            protocol::write(&Message::Failure(error), &mut stdout)?;
        }
        #[cfg(windows)]
        if native_stopped {
            bail!("Native Bluetooth worker stopped");
        }
        if Instant::now() >= progress_at {
            protocol::write(&Message::NativeProgress(handle.progress()), &mut stdout)?;
            progress_at = Instant::now() + PROGRESS_INTERVAL;
        }
    }
    link.set_mapping_profile(false);
    link.end();
    drop(handle);
    Ok(())
}

#[cfg(windows)]
struct NativeWake(thread::Thread);

#[cfg(windows)]
impl Wake for NativeWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg(windows)]
fn idle_command(
    commands: &mpsc::Receiver<Command>,
    state: &watch::Receiver<Snapshot>,
    waker: &Waker,
    progress_at: Instant,
) -> Result<Command, mpsc::RecvTimeoutError> {
    match commands.try_recv() {
        Ok(command) => return Ok(command),
        Err(mpsc::TryRecvError::Disconnected) => return Err(mpsc::RecvTimeoutError::Disconnected),
        Err(mpsc::TryRecvError::Empty) => {}
    }
    // Poll a clone so the status publisher still sees the change, including on shutdown.
    let mut updates = state.clone();
    let mut changed = std::pin::pin!(updates.changed());
    if changed
        .as_mut()
        .poll(&mut Context::from_waker(waker))
        .is_pending()
    {
        thread::park_timeout(progress_at.saturating_duration_since(Instant::now()));
    }
    commands.recv_timeout(Duration::ZERO)
}

fn changed_status<'a>(
    last: &'a mut Option<Message>,
    native: watch::Ref<'_, Snapshot>,
    generation: u64,
    available: bool,
) -> Option<&'a Message> {
    let ready = native.ready && native.generation == generation;
    if let Some(Message::Status {
        state,
        input_available,
    }) = last
    {
        let link_changed = state.ready != ready || *input_available != available;
        let snapshot_changed = native.has_changed() && {
            // Compare the native fields; readiness on the wire is gated by the link generation.
            state.ready = native.ready;
            **state != *native
        };
        if snapshot_changed {
            state.as_mut().clone_from(&native);
        }
        state.ready = ready;
        *input_available = available;
        if !link_changed && !snapshot_changed {
            return None;
        }
    } else {
        let mut state = Box::new(native.clone());
        state.ready = ready;
        *last = Some(Message::Status {
            state,
            input_available: available,
        });
    }
    last.as_ref()
}

// Pump Core Bluetooth once per bounded IPC batch, not once per mouse sample.
// The scheduler can then coalesce unsent motion without accumulating 1 ms of
// run-loop waiting for every event from a high-polling-rate mouse.
fn command_batch(
    commands: &mpsc::Receiver<Command>,
    first: Result<Command, mpsc::RecvTimeoutError>,
) -> Option<impl Iterator<Item = Command> + '_> {
    let first = match first {
        Ok(command) => Some(command),
        Err(mpsc::RecvTimeoutError::Timeout) => None,
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
    };
    #[cfg(target_os = "macos")]
    const LIMIT: usize = 256;
    #[cfg(windows)]
    const LIMIT: usize = 1;
    // Windows still handles one command per iteration. Neither platform
    // allocates a temporary batch or blocks while draining the remaining work.
    let remaining = if first.is_some() { LIMIT - 1 } else { 0 };
    Some(first.into_iter().chain(commands.try_iter().take(remaining)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_and_same_value_watch_updates_preserve_the_cached_status() {
        let (tx, mut rx) = watch::channel(Snapshot {
            generation: 1,
            ready: true,
            targets: vec![taprelay_core::state::Target::default()],
            ..Default::default()
        });
        let mut last = None;
        let mut poll = |generation, available| {
            changed_status(&mut last, rx.borrow_and_update(), generation, available).map(|status| {
                let Message::Status {
                    state,
                    input_available,
                } = status
                else {
                    unreachable!()
                };
                (state.ready, *input_available, state.targets.as_ptr())
            })
        };
        let (ready, available, targets) = poll(1, false).unwrap();
        assert!(ready && !available);
        assert!(poll(1, false).is_none());
        tx.send_modify(|_| {});
        assert!(poll(1, false).is_none());
        assert_eq!(poll(1, true), Some((true, true, targets)));
        assert_eq!(poll(2, true), Some((false, true, targets)));
        tx.send_modify(|s| s.ready = false);
        assert!(poll(2, true).is_none());
        tx.send_modify(|s| s.ready = true);
        assert!(poll(2, true).is_none());
        assert_eq!(poll(1, true), Some((true, true, targets)));
        tx.send_modify(|s| s.ready = false);
        assert_eq!(poll(1, true), Some((false, true, targets)));
        assert_eq!(poll(1, false), Some((false, false, targets)));
    }

    #[test]
    fn a_final_native_status_is_delivered_once_after_the_sender_closes() {
        let (tx, mut rx) = watch::channel(Snapshot::default());
        let mut last = None;
        assert!(changed_status(&mut last, rx.borrow_and_update(), 1, false).is_some());
        tx.send_modify(|s| s.last_error = Some("native worker failed".into()));
        drop(tx);
        let Some(Message::Status { state, .. }) =
            changed_status(&mut last, rx.borrow_and_update(), 1, false)
        else {
            panic!("missing final status")
        };
        assert_eq!(state.last_error.as_deref(), Some("native worker failed"));
        assert!(changed_status(&mut last, rx.borrow_and_update(), 1, false).is_none());
    }

    #[test]
    fn idle_batch_is_empty_and_disconnection_ends_the_worker() {
        let (tx, rx) = mpsc::channel();
        assert_eq!(
            command_batch(&rx, rx.recv_timeout(Duration::ZERO))
                .unwrap()
                .count(),
            0
        );
        drop(tx);
        assert!(command_batch(&rx, rx.recv_timeout(Duration::ZERO)).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn idle_wait_keeps_native_updates_unread_and_drains_commands_before_eof() {
        let (tx, rx) = mpsc::channel();
        let (updates, mut state) = watch::channel(Snapshot::default());
        let waker = Waker::from(Arc::new(NativeWake(thread::current())));
        let deadline = Instant::now() + PROGRESS_INTERVAL;
        updates.send_modify(|s| s.service = true);
        assert!(matches!(
            idle_command(&rx, &state, &waker, deadline),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        assert!(state.borrow_and_update().has_changed());
        tx.send(Command::Shutdown).unwrap();
        drop(tx);
        assert!(matches!(
            idle_command(&rx, &state, &waker, deadline),
            Ok(Command::Shutdown)
        ));
        assert!(matches!(
            idle_command(&rx, &state, &waker, deadline),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn windows_keeps_one_command_per_iteration() {
        let (tx, rx) = mpsc::channel();
        tx.send(Command::Refresh).unwrap();
        tx.send(Command::Shutdown).unwrap();
        let mut batch = command_batch(&rx, rx.recv_timeout(Duration::ZERO)).unwrap();
        assert!(matches!(batch.next(), Some(Command::Refresh)));
        assert!(batch.next().is_none());
        assert!(matches!(
            command_batch(&rx, rx.recv_timeout(Duration::ZERO))
                .unwrap()
                .next(),
            Some(Command::Shutdown)
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_loop_drains_bursts_in_bounded_batches_without_reordering_shutdown() {
        let (tx, rx) = mpsc::channel();
        for id in 0..512 {
            tx.send(Command::Arm { generation: id }).unwrap();
        }
        tx.send(Command::Shutdown).unwrap();
        drop(tx);
        for start in [0, 256] {
            let batch: Vec<_> = command_batch(&rx, rx.recv_timeout(Duration::ZERO))
                .unwrap()
                .collect();
            assert_eq!(batch.len(), 256);
            for (index, command) in batch.into_iter().enumerate() {
                assert!(
                    matches!(command,Command::Arm {generation} if generation==start+index as u64)
                );
            }
        }
        assert!(matches!(
            command_batch(&rx, rx.recv_timeout(Duration::ZERO))
                .unwrap()
                .collect::<Vec<_>>()
                .as_slice(),
            [Command::Shutdown]
        ));
        assert!(command_batch(&rx, rx.recv_timeout(Duration::ZERO)).is_none());
    }
}
