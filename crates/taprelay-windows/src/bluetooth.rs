mod authorization;
mod discovery;
mod maintenance;
mod publication;
mod report;
mod restore;
mod sender;
use std::{
    cell::RefCell,
    collections::BTreeSet,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use taprelay_core::devices::{
    AdapterState, Availability, Coordinator, DeviceError, PairingHandoff,
};
use taprelay_core::{
    command::QueuedCommand,
    hid,
    metadata::{Metadata, MetadataCache},
    ports::BackendError,
    state::{Knowledge, Snapshot, Target, TransportActivity},
};
use tokio::sync::watch;
use windows::{
    Devices::{
        Bluetooth::{BluetoothError, BluetoothLEDevice, GenericAttributeProfile::*},
        Enumeration::{DeviceInformation, DeviceInformationKind},
        Radios::{Radio, RadioState},
    },
    Foundation::{IPropertyValue, TypedEventHandler},
    Storage::Streams::{DataReader, DataWriter, IBuffer},
    core::{GUID, HSTRING, Interface},
};

fn identity_properties() -> windows_collections::IIterable<HSTRING> {
    vec![
        HSTRING::from("System.Devices.Aep.IsPresent"),
        HSTRING::from("System.Devices.Aep.IsConnected"),
        HSTRING::from("System.Devices.Aep.IsPaired"),
        HSTRING::from("System.Devices.Aep.Bluetooth.Cod.Major"),
        HSTRING::from("System.Devices.Aep.Bluetooth.Cod.Minor"),
        HSTRING::from("System.Devices.Aep.Bluetooth.Le.Appearance.Category"),
        HSTRING::from("System.Devices.Aep.Bluetooth.Le.Appearance.Subcategory"),
        HSTRING::from("System.Devices.Aep.ContainerId"),
        HSTRING::from("System.Devices.Aep.DeviceAddress"),
        // BluetoothLEDevice.DeviceInformation is often a Device object rather
        // than an AssociationEndpoint. Request both identity shapes so a GATT
        // session can be joined to the discovery row for the same peer.
        HSTRING::from("System.Devices.ContainerId"),
        HSTRING::from("System.Devices.DeviceInstanceId"),
        HSTRING::from("System.Devices.Parent"),
    ]
    .into()
}
fn device_identity(info: &DeviceInformation) -> Vec<String> {
    let Ok(properties) = info.Properties() else {
        return vec![];
    };
    let mut keys = vec![];
    for property in [
        "System.Devices.Aep.ContainerId",
        "System.Devices.ContainerId",
    ] {
        if let Ok(guid) = properties
            .Lookup(&HSTRING::from(property))
            .and_then(|v| v.cast::<IPropertyValue>())
            .and_then(|v| v.GetGuid())
            && guid != GUID::from_u128(0)
        {
            keys.push(format!("aep-container:{guid:?}"));
        }
    }
    for property in ["System.Devices.DeviceInstanceId", "System.Devices.Parent"] {
        if let Ok(value) = properties
            .Lookup(&HSTRING::from(property))
            .and_then(|v| v.cast::<IPropertyValue>())
            .and_then(|v| v.GetString())
        {
            let value = value.to_string();
            if !value.is_empty() {
                keys.push(format!("device-instance:{value}"));
            }
        }
    }
    if let Ok(address) = properties
        .Lookup(&HSTRING::from("System.Devices.Aep.DeviceAddress"))
        .and_then(|v| v.cast::<IPropertyValue>())
        .and_then(|v| v.GetString())
    {
        let address: String = address
            .to_string()
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if address.len() == 12 {
            keys.push(format!("bluetooth-address:{address}"));
        }
    }
    keys
}
fn add_bluetooth_address(keys: &mut Vec<String>, address: u64) {
    if address != 0 {
        keys.push(format!("bluetooth-address:{address:012x}"));
    }
}

const HID_SERVICE: u16 = 0x1812;
const BATTERY_SERVICE: u16 = 0x180f;
const HID_INFORMATION_CHARACTERISTIC: u16 = 0x2a4a;
const REPORT_MAP_CHARACTERISTIC: u16 = 0x2a4b;
const HID_CONTROL_POINT_CHARACTERISTIC: u16 = 0x2a4c;
const REPORT_CHARACTERISTIC: u16 = 0x2a4d;
const PROTOCOL_MODE_CHARACTERISTIC: u16 = 0x2a4e;
const PROTOCOL_MODE: [u8; 1] = hid::PROTOCOL_MODE;
// Windows reserves the Device Information Service (0x180A), so do not try to
// publish it: CreateAsync returns DisabledByPolicy and aborts the whole build.
const ADVERTISED_SERVICES: &[u16] = &[HID_SERVICE, BATTERY_SERVICE];
#[cfg(test)]
const HID_CHARACTERISTICS: &[u16] = &[
    HID_INFORMATION_CHARACTERISTIC,
    REPORT_MAP_CHARACTERISTIC,
    REPORT_CHARACTERISTIC,
    HID_CONTROL_POINT_CHARACTERISTIC,
    PROTOCOL_MODE_CHARACTERISTIC,
];

fn extended_identity(info: &DeviceInformation) -> windows::core::Result<Vec<String>> {
    let keys = device_identity(info);
    if !keys.is_empty() {
        return Ok(keys);
    }
    let kind = info.Kind()?;
    let details = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
        &info.Id()?,
        &identity_properties(),
        kind,
    )?
    .join()?;
    let keys = device_identity(&details);
    if !keys.is_empty() || kind == DeviceInformationKind::AssociationEndpoint {
        return Ok(keys);
    }
    // A GATT session can expose a Device id while discovery owns the related
    // AssociationEndpoint. Ask Windows for that endpoint as a final identity
    // bridge; a failure here is non-fatal because the live Bluetooth address
    // is added by the caller when available.
    Ok(
        DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
            &info.Id()?,
            &identity_properties(),
            DeviceInformationKind::AssociationEndpoint,
        )?
        .join()
        .map(|endpoint| device_identity(&endpoint))
        .unwrap_or(keys),
    )
}

pub enum Request {
    Select(String),
    Send(
        QueuedCommand,
        tokio::sync::oneshot::Sender<Result<(), BackendError>>,
    ),
    Refresh,
    Pair(String),
}
pub struct BleHandle {
    commands: mpsc::SyncSender<Request>,
    pub state: watch::Receiver<Snapshot>,
    stop: Arc<AtomicBool>,
    revision: Arc<AtomicU64>,
    progress: Arc<AtomicU64>,
    thread: Option<thread::JoinHandle<()>>,
    hid_sender: Arc<sender::Sender>,
}
impl BleHandle {
    /// Advances only on the native control thread, never on GATT callbacks or IPC.
    pub fn progress(&self) -> u64 {
        self.progress.load(Ordering::Acquire)
    }
    pub fn input_link(&self) -> taprelay_core::passthrough::InputLink {
        self.hid_sender.link.clone()
    }
    pub fn request(&self, request: Request) -> Result<(), BackendError> {
        self.commands
            .try_send(request)
            .map_err(|_| BackendError::Unavailable("Bluetooth control queue unavailable".into()))?;
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
        Ok(())
    }

    pub fn is_finished(&self) -> bool {
        self.state.has_changed().is_err() || self.thread.as_ref().is_none_or(|t| t.is_finished())
    }
    pub fn invalidate_commands(&self) -> u64 {
        // UI invalidation and native subscription/radio/session transitions
        // share one monotonic generation; queued input may not cross it.
        self.revision.fetch_add(1, Ordering::AcqRel) + 1
    }
    pub fn start(
        remembered: Option<Target>,
        profile: hid::Profile,
        publish: bool,
    ) -> Result<Self, BackendError> {
        let (commands, rx) = mpsc::sync_channel(8);
        let (tx, state) = watch::channel(Snapshot {
            service: false,
            service_paused: !publish,
            hid_profile: profile,
            ..Default::default()
        });
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let revision = Arc::new(AtomicU64::new(1));
        let progress = Arc::new(AtomicU64::new(0));
        let worker_progress = progress.clone();
        let hid_sender = Arc::new(sender::Sender::new(revision.clone())?);
        let worker_sender = hid_sender.clone();
        let worker_revision = revision.clone();
        let thread = thread::Builder::new()
            .name("taprelay-bluetooth".into())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Result<(), BackendError> {
                        let startup_restore = Rc::new(RefCell::new(restore::Restore::new(
                            remembered,
                            Instant::now(),
                        )));
                        let _apartment = super::Apartment::new()?;
                        let mut discovery = discovery::Discovery::new();
                        let manager = Rc::new(RefCell::new(Coordinator::default()));
                        let mut publication =
                            publication::Publication::new(publish, Instant::now());
                        let mut server: Option<Server> = None;
                        let mut refresh_at = Instant::now();
                        while !stopping.load(Ordering::Acquire) {
                            worker_progress.fetch_add(1, Ordering::Release);
                            let previous_adapter = discovery.adapter;
                            let previous_adapter_id = discovery.adapter_id.clone();
                            if let Err(e) = discovery.tick() {
                                tracing::error!("Bluetooth discovery: {e}");
                                discovery.fail();
                            }
                            if discovery.adapter == AdapterState::Available
                                && (previous_adapter != AdapterState::Available
                                    || previous_adapter_id != discovery.adapter_id)
                            {
                                worker_revision.fetch_add(1, Ordering::AcqRel);
                                publication.adapter_changed();
                            }
                            if publication.due(
                                server.is_some(),
                                discovery.adapter == AdapterState::Available,
                                Instant::now(),
                            ) {
                                // Drop the old server on its own worker before publishing another.
                                if let Some(current) = &server {
                                    publication.selection = startup_restore
                                        .borrow_mut()
                                        .service_recreated(&current.state, Instant::now());
                                }
                                server.take();
                                manager.borrow_mut().disconnect();
                                tx.send_replace(Snapshot {
                                    generation: worker_revision.load(Ordering::Acquire),
                                    activity: TransportActivity::CheckingEnvironment,
                                    selected: publication.selection.clone(),
                                    ..Default::default()
                                });
                                match Server::create(
                                    worker_sender.clone(),
                                    tx.clone(),
                                    worker_revision.clone(),
                                    manager.clone(),
                                    startup_restore.clone(),
                                    publication.selection.clone(),
                                    profile,
                                ) {
                                    Ok(mut s) => {
                                        if let Some(id) = publication.selection.clone() {
                                            manager.borrow_mut().connect(
                                                &s.state,
                                                id.clone(),
                                                Instant::now(),
                                            );
                                            if let Err(e) = s.select(Some(id)) {
                                                s.fail(&e);
                                            }
                                        }
                                        server = Some(s);
                                    }
                                    Err(e) => {
                                        tracing::error!("{e}");
                                        tx.send_modify(|s| s.last_error = Some(e.to_string()));
                                    }
                                }
                                publication.attempted(Instant::now());
                                refresh_at = Instant::now();
                            }
                            let subscription_refresh =
                                server.as_ref().is_some_and(|s| s.refresh_signal.take());
                            let mut rebuild = false;
                            if subscription_refresh || Instant::now() >= refresh_at {
                                let candidates = discovery.inventory.merged();
                                if let Some(s) = &mut server {
                                    s.connected = candidates;
                                    s.state.adapter_state = discovery.adapter;
                                    s.state.discovery = discovery.state;
                                    if subscription_refresh
                                        || startup_restore
                                            .borrow()
                                            .refresh_due(discovery.adapter, Instant::now())
                                    {
                                        match s.refresh() {
                                            Ok(()) => {
                                                s.try_startup_restore();
                                                startup_restore.borrow_mut().observe(
                                                    &s.state,
                                                    worker_revision.load(Ordering::Acquire),
                                                );
                                            }
                                            Err(e) => {
                                                // Invalid GATT objects (for example a
                                                // session that closed while it was being
                                                // read) and an advertisement stuck in
                                                // Aborted both keep failing forever. Do
                                                // not turn that into a permanent startup
                                                // error; rebuild the service instead.
                                                tracing::warn!(%e, "GATT state refresh failed; rebuilding Bluetooth service");
                                                rebuild = true;
                                            }
                                        }
                                    } else if discovery.adapter != AdapterState::Available {
                                        s.state.ready = false;
                                        s.state.adapter = false;
                                        s.state.broadcasting = false;
                                    }
                                    if s.state.selected.is_none() {
                                        manager.borrow_mut().disconnect();
                                    }
                                    s.publish();
                                } else {
                                    tx.send_modify(|state| {
                                        state.targets = candidates;
                                        state.adapter_state = discovery.adapter;
                                        state.adapter =
                                            discovery.adapter == AdapterState::Available;
                                        state.discovery = discovery.state;
                                        state.selected = publication.selection.clone();
                                        manager.borrow_mut().reconcile(state, Instant::now());
                                    });
                                }
                                refresh_at = Instant::now() + Duration::from_millis(100);
                            }
                            if rebuild {
                                if let Some(current) = &server {
                                    publication.selection = startup_restore
                                        .borrow_mut()
                                        .service_recreated(&current.state, Instant::now());
                                }
                                server.take();
                                manager.borrow_mut().disconnect();
                            }
                            let request = match rx.try_recv() {
                                Ok(request) => Ok(request),
                                Err(mpsc::TryRecvError::Disconnected) => {
                                    Err(mpsc::RecvTimeoutError::Disconnected)
                                }
                                Err(mpsc::TryRecvError::Empty) => {
                                    thread::park_timeout(
                                        refresh_at.saturating_duration_since(Instant::now()),
                                    );
                                    Err(mpsc::RecvTimeoutError::Timeout)
                                }
                            };
                            match request {
                                Ok(Request::Refresh) => {
                                    discovery.restart();
                                    refresh_at = Instant::now();
                                }
                                Ok(Request::Pair(id)) => {
                                    startup_restore.borrow_mut().cancel("pair");
                                    let candidate = tx
                                        .borrow()
                                        .targets
                                        .iter()
                                        .find(|t| t.matches_id(&id))
                                        .cloned();
                                    if let Some(target) = candidate {
                                        if !manager.borrow_mut().pair(target, Instant::now()) {
                                            continue;
                                        }
                                        if let Err(e) =
                                            super::desktop::open("ms-settings:bluetooth")
                                        {
                                            tracing::error!("Open pairing settings: {e}");
                                            manager.borrow_mut().cancel_pairing();
                                            if let Some(s) = &mut server {
                                                s.state.device_error =
                                                    Some(DeviceError::PairingLaunchFailed);
                                                s.state.pairing_handoff = PairingHandoff::Idle;
                                            }
                                        } else if let Some(s) = &mut server {
                                            s.state.pairing_handoff = PairingHandoff::WaitingForOS;
                                        }
                                    }
                                }
                                Ok(Request::Select(id)) => {
                                    startup_restore.borrow_mut().cancel("select");
                                    if server.is_none() {
                                        publication.select(id);
                                        continue;
                                    }
                                    if let Some(s) = &mut server {
                                        if !manager.borrow_mut().connect(
                                            &s.state,
                                            id.clone(),
                                            Instant::now(),
                                        ) {
                                            continue;
                                        }
                                        s.state.device_error = None;
                                        s.state.pairing_handoff = PairingHandoff::Idle;
                                        if let Err(e) = s.select(Some(id)) {
                                            s.fail(&e);
                                        }
                                    }
                                }
                                Ok(Request::Send(c, reply)) => {
                                    let result = if let Some(s) = &mut server {
                                        s.send(c)
                                    } else {
                                        Err(BackendError::Unavailable(
                                            "Bluetooth service is not running".into(),
                                        ))
                                    };
                                    if let Err(e) = &result
                                        && !matches!(e, BackendError::Stale)
                                        && let Some(s) = &mut server
                                    {
                                        s.fail(e);
                                    }
                                    let _ = reply.send(result);
                                }

                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                            }
                        }
                        server.take();
                        Ok(())
                    },
                ))
                .unwrap_or_else(|_| {
                    Err(BackendError::Unavailable(
                        "Bluetooth worker panicked; retry to restart".into(),
                    ))
                });
                if let Err(e) = outcome {
                    tracing::error!("{e}");
                    tx.send_modify(|s| {
                        taprelay_core::devices::revoke_session(s);
                        s.service = false;
                        s.last_error = Some(e.to_string());
                    });
                }
            })
            .map_err(|e| BackendError::Unavailable(format!("Start Bluetooth worker: {e}")))?;
        Ok(Self {
            commands,
            state,
            stop,
            revision,
            progress,
            thread: Some(thread),
            hid_sender,
        })
    }
}
impl Drop for BleHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.commands.try_send(Request::Refresh);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let deadline = Instant::now() + Duration::from_secs(2);
            while !t.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
            if t.is_finished() {
                if t.join().is_err() {
                    tracing::error!("Bluetooth worker panicked during shutdown");
                }
            } else {
                tracing::error!(
                    "Native operation still pending at shutdown; remote release cannot be guaranteed"
                );
            }
        }
    }
}
fn uuid(id: u16) -> GUID {
    GUID::from_u128(((id as u128) << 96) | 0x00001000800000805f9b34fb)
}
fn buffer(bytes: &[u8]) -> windows::core::Result<IBuffer> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(bytes)?;
    writer.DetachBuffer()
}
fn api<T>(name: &'static str, r: windows::core::Result<T>) -> Result<T, BackendError> {
    r.map_err(|e| super::native_error(name, e))
}
fn callback(f: impl FnOnce() -> windows::core::Result<()>) -> windows::core::Result<()> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => {
            tracing::error!("GATT request: {e}");
            Err(e)
        }
        Err(_) => {
            tracing::error!("GATT callback panicked; request failed (see panic log)");
            Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004005u32 as i32,
            )))
        }
    }
}

fn active_subscriber(target: Option<&Target>) -> bool {
    target.is_some_and(|t| t.link == Knowledge::Yes && t.subscribed == Knowledge::Yes)
}

fn native_peer(
    client: &GattSubscribedClient,
) -> windows::core::Result<authorization::Peer<GattSession>> {
    let session = client.Session()?;
    Ok(authorization::Peer {
        id: session.DeviceId()?.Id()?.to_string(),
        active: session.SessionStatus()? == GattSessionStatus::Active,
        session,
    })
}

fn subscribed_peer(
    characteristic: &GattLocalCharacteristic,
    id: &str,
) -> windows::core::Result<Option<(GattSubscribedClient, authorization::Peer<GattSession>)>> {
    for client in characteristic.SubscribedClients()? {
        let native_id = match client
            .Session()
            .and_then(|session| session.DeviceId())
            .and_then(|id| id.Id())
        {
            Ok(id) => id,
            Err(error) => {
                tracing::warn!(%error, "Unreadable report subscriber identity");
                continue;
            }
        };
        if native_id == id {
            let peer = native_peer(&client)?;
            return Ok(Some((client, peer)));
        }
    }
    Ok(None)
}

fn record_hid_suspend(suspended: &Mutex<BTreeSet<String>>, id: String, value: bool) {
    tracing::info!(device_id = %id, suspended = value, "HID power state changed");
    // Control Point power state belongs to its writer, not every HID session.
    // refresh() applies it to the selected receiver before configuring input.
    let mut suspended = suspended.lock().unwrap_or_else(|e| e.into_inner());
    if value {
        suspended.insert(id);
    } else {
        suspended.remove(&id);
    }
}

fn startup_restore_candidate(
    remembered: &Target,
    targets: &[Target],
    suspended: &BTreeSet<String>,
) -> Option<String> {
    targets
        .iter()
        .find(|target| {
            target.same_device(remembered)
                && active_subscriber(Some(target))
                && !suspended.contains(&target.id)
        })
        .map(|target| target.id.clone())
}

fn selected_subscriber_index(
    selected: &str,
    targets: &[Target],
    subscribers: &[Target],
) -> Option<usize> {
    let selected_target = targets.iter().find(|target| target.matches_id(selected));
    subscribers.iter().position(|subscriber| {
        selected_target.is_some_and(|target| target.same_device(subscriber))
            || subscriber.matches_id(selected)
    })
}

fn inherit_aliases(target: &mut Target, previous: &[Target]) {
    if let Some(previous) = previous.iter().find(|t| t.same_device(target)) {
        target.aliases.extend(previous.aliases.iter().cloned());
        if target.id != previous.id {
            target.aliases.push(previous.id.clone());
        }
        target.aliases.sort();
        target.aliases.dedup();
    }
}

fn apply_paired_names(targets: &mut [Target], paired: &[Target]) {
    for target in targets {
        if let Some(known) = paired.iter().find(|known| {
            known.pairing == Knowledge::Yes
                && !known.name.trim().is_empty()
                && known.same_device(target)
        }) {
            target.name.clone_from(&known.name);
        }
    }
}

// Every publication, including refresh/notify intermediate snapshots, must use
// the same lifecycle projection as the worker loop.
fn publish_snapshot(
    updates: &watch::Sender<Snapshot>,
    state: &mut Snapshot,
    manager: &mut Coordinator,
) {
    manager.reconcile(state, Instant::now());
    if *updates.borrow() != *state {
        updates.send_replace(state.clone());
    }
}

struct ReportCharacteristic {
    kind: hid::ReportKind,
    characteristic: GattLocalCharacteristic,
    read_token: i64,
    subscription_token: i64,
    current: Arc<Mutex<report::ReportState>>,
}

struct Server {
    profile: hid::Profile,
    sender: Arc<sender::Sender>,
    manager: Rc<RefCell<Coordinator>>,
    providers: Vec<GattServiceProvider>,
    reports: Vec<ReportCharacteristic>,
    control: Option<GattLocalCharacteristic>,
    protocol: Option<GattLocalCharacteristic>,
    write_token: Option<i64>,
    protocol_token: Option<i64>,
    session: Option<(GattSession, i64)>,
    report_sessions: Vec<(GattSession, i64)>,
    maintained_session: Option<GattSession>,
    link_device: Option<BluetoothLEDevice>,
    radio: Radio,
    radio_token: Option<i64>,
    advertisement_tokens: Vec<i64>,
    advertisement_retried: bool,
    revision: Arc<AtomicU64>,
    authorization: Arc<authorization::Authorization<GattSession>>,
    refresh_signal: Arc<authorization::Refresh>,
    suspended: Arc<Mutex<BTreeSet<String>>>,
    selected_clients: [Option<GattSubscribedClient>; 3],
    state: Snapshot,
    updates: watch::Sender<Snapshot>,
    synced: bool,
    synced_reports: [bool; 3],
    generation_started: Instant,
    retry_at: Instant,
    maintenance: maintenance::Maintenance,
    connected: Vec<Target>,
    metadata: MetadataCache,
    startup_restore: Rc<RefCell<restore::Restore>>,
}
impl Server {
    fn create(
        sender: Arc<sender::Sender>,
        updates: watch::Sender<Snapshot>,
        revision: Arc<AtomicU64>,
        manager: Rc<RefCell<Coordinator>>,
        startup_restore: Rc<RefCell<restore::Restore>>,
        selected: Option<String>,
        profile: hid::Profile,
    ) -> Result<Self, BackendError> {
        let d = super::diagnostics::doctor()?;
        tracing::info!(adapter = ?d.adapter_id, radio = ?d.radio_name, peripheral = ?d.peripheral_role, low_energy = ?d.low_energy, "Bluetooth capabilities inspected");
        updates.send_modify(|s| {
            s.adapter = d.adapter_present && d.radio_on == Some(true) && d.low_energy == Some(true);
            s.peripheral = d.peripheral_role == Some(true);
        });
        if let Some(issue) = d.issue {
            return Err(BackendError::Unavailable(issue));
        }
        let radio = api(
            "BluetoothAdapter.GetRadioAsync",
            (|| {
                windows::Devices::Bluetooth::BluetoothAdapter::GetDefaultAsync()?
                    .join()?
                    .GetRadioAsync()?
                    .join()
            })(),
        )?;
        let initial_generation = revision.load(Ordering::Acquire);
        let authorization = Arc::new(authorization::Authorization::new(
            profile,
            revision.clone(),
            sender.link.clone(),
        ));
        let mut s = Self {
            profile,
            sender,
            manager,
            providers: vec![],
            reports: vec![],
            control: None,
            protocol: None,
            write_token: None,
            protocol_token: None,
            session: None,
            report_sessions: vec![],
            maintained_session: None,
            link_device: None,
            radio,
            radio_token: None,
            advertisement_tokens: vec![],
            advertisement_retried: false,
            revision,
            authorization,
            refresh_signal: Arc::new(authorization::Refresh::new()),
            suspended: Arc::new(Mutex::new(BTreeSet::new())),
            selected_clients: std::array::from_fn(|_| None),
            state: Snapshot {
                generation: initial_generation,
                hid_profile: profile,
                selected,
                activity: TransportActivity::Publishing,
                adapter: true,
                peripheral: true,
                service: false,
                ..Default::default()
            },
            updates,
            synced: false,
            synced_reports: [false; 3],
            generation_started: Instant::now(),
            retry_at: Instant::now(),
            maintenance: maintenance::Maintenance::new(Instant::now()),
            connected: vec![],
            metadata: MetadataCache::default(),
            startup_restore,
        };
        api("GATT service construction", s.build())?;
        // StartAdvertising completes asynchronously and can transiently report Aborted.
        // Do not start it again while the original request is still progressing.
        s.retry_at = Instant::now() + Duration::from_secs(3);
        s.state.service = true;
        s.state.activity = TransportActivity::Idle;
        s.publish();
        Ok(s)
    }
    fn build(&mut self) -> windows::core::Result<()> {
        let authorization = self.authorization.clone();
        let refresh = self.refresh_signal.clone();
        let radio = self.radio.clone();
        self.radio_token = Some(self.radio.StateChanged(&TypedEventHandler::new(
            move |_, _| {
                callback(|| {
                    authorization.reconcile(|selected| {
                        selected.radio_on =
                            radio.State().is_ok_and(|state| state == RadioState::On);
                    });
                    refresh.signal();
                    tracing::info!("Bluetooth radio state changed");
                    Ok(())
                })
            },
        ))?);
        for service in ADVERTISED_SERVICES {
            let result = GattServiceProvider::CreateAsync(uuid(*service))?.join()?;
            if result.Error()? != BluetoothError::Success {
                return Err(windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    format!("GattServiceProvider {service:04x}: {:?}", result.Error()?),
                ));
            }
            let p = result.ServiceProvider()?;
            self.providers.push(p.clone());
            self.advertisement_tokens
                .push(p.AdvertisementStatusChanged(&TypedEventHandler::<
                    GattServiceProvider,
                    GattServiceProviderAdvertisementStatusChangedEventArgs,
                >::new(move |_, args| {
                    callback(|| {
                        if let Some(args) = args.as_ref() {
                            tracing::info!(
                                "Advertising {service:04x}: {:?}; error={:?}",
                                args.Status()?,
                                args.Error()?
                            );
                        }
                        Ok(())
                    })
                }))?);
            if *service == HID_SERVICE {
                characteristic(
                    &p,
                    HID_INFORMATION_CHARACTERISTIC,
                    GattCharacteristicProperties::Read,
                    Some(&hid::HID_INFORMATION),
                )?;
                characteristic(
                    &p,
                    REPORT_MAP_CHARACTERISTIC,
                    GattCharacteristicProperties::Read,
                    Some(self.profile.report_map()),
                )?;
                let protocol = characteristic(
                    &p,
                    PROTOCOL_MODE_CHARACTERISTIC,
                    GattCharacteristicProperties::Read
                        | GattCharacteristicProperties::WriteWithoutResponse,
                    Some(&PROTOCOL_MODE),
                )?;
                self.protocol_token = Some(protocol.WriteRequested(&TypedEventHandler::<
                    GattLocalCharacteristic,
                    GattWriteRequestedEventArgs,
                >::new(
                    move |_, args| {
                        callback(|| {
                            let args = args.as_ref().ok_or_else(windows::core::Error::empty)?;
                            let deferral = args.GetDeferral()?;
                            let result = (|| {
                                let request = args.GetRequestAsync()?.join()?;
                                let reader = DataReader::FromBuffer(&request.Value()?)?;
                                if request.Offset()? == 0 && reader.UnconsumedBufferLength()? == 1 {
                                    let value = reader.ReadByte()?;
                                    if value != PROTOCOL_MODE[0] {
                                        tracing::warn!(
                                            value,
                                            "Ignoring unsupported HID protocol mode"
                                        );
                                    }
                                }
                                Ok(())
                            })();
                            deferral.Complete()?;
                            result
                        })
                    },
                ))?);
                self.protocol = Some(protocol);
                for &kind in self.profile.reports() {
                    let report = self.create_report_characteristic(&p, kind)?;
                    self.reports.push(report);
                }
                let control = characteristic(
                    &p,
                    HID_CONTROL_POINT_CHARACTERISTIC,
                    GattCharacteristicProperties::WriteWithoutResponse,
                    None,
                )?;
                self.control = Some(control.clone());
                let suspended = self.suspended.clone();
                let authorization = self.authorization.clone();
                let refresh = self.refresh_signal.clone();
                self.write_token =
                    Some(control.WriteRequested(&TypedEventHandler::<
                        GattLocalCharacteristic,
                        GattWriteRequestedEventArgs,
                    >::new(move |_, args| {
                        callback(|| {
                            let args = args.as_ref().ok_or_else(windows::core::Error::empty)?;
                            let deferral = args.GetDeferral()?;
                            let result = (|| {
                                let r = args.GetRequestAsync()?.join()?;
                                let reader = DataReader::FromBuffer(&r.Value()?)?;
                                if r.Offset()? == 0 && reader.UnconsumedBufferLength()? == 1 {
                                    let v = reader.ReadByte()?;
                                    if v <= 1 {
                                        let id = args.Session()?.DeviceId()?.Id()?.to_string();
                                        authorization.reconcile(|selected| {
                                            record_hid_suspend(&suspended, id.clone(), v == 0);
                                            if selected.reports[0]
                                                .as_ref()
                                                .is_some_and(|peer| peer.id == id)
                                            {
                                                selected.suspended = v == 0;
                                            }
                                        });
                                        refresh.signal();
                                    }
                                }
                                Ok(())
                            })();
                            deferral.Complete()?;
                            result
                        })
                    }))?);
            } else if *service == BATTERY_SERVICE {
                characteristic(&p, 0x2a19, GattCharacteristicProperties::Read, Some(&[100]))?;
            }
            advertise(&p)?;
            tracing::info!(profile = ?self.profile, "GATT service {service:04x} created; advertising requested");
        }
        Ok(())
    }

    fn create_report_characteristic(
        &mut self,
        service: &GattServiceProvider,
        kind: hid::ReportKind,
    ) -> windows::core::Result<ReportCharacteristic> {
        let characteristic = characteristic(
            service,
            REPORT_CHARACTERISTIC,
            GattCharacteristicProperties::Read | GattCharacteristicProperties::Notify,
            None,
        )?;
        let params = GattLocalDescriptorParameters::new()?;
        params.SetStaticValue(&buffer(&kind.reference())?)?;
        params.SetReadProtectionLevel(GattProtectionLevel::EncryptionRequired)?;
        let reference = characteristic
            .CreateDescriptorAsync(uuid(0x2908), &params)?
            .join()?;
        if reference.Error()? != BluetoothError::Success {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80004005u32 as i32),
                format!("Report Reference {:?}: {:?}", kind, reference.Error()?),
            ));
        }

        let current = Arc::new(Mutex::new(report::ReportState::new(kind)));
        let read_current = current.clone();
        let read_revision = self.revision.clone();
        let read_token = characteristic.ReadRequested(&TypedEventHandler::<
            GattLocalCharacteristic,
            GattReadRequestedEventArgs,
        >::new(move |_, args| {
            callback(|| {
                let args = args.as_ref().ok_or_else(windows::core::Error::empty)?;
                let deferral = args.GetDeferral()?;
                let result = (|| {
                    let request = args.GetRequestAsync()?.join()?;
                    let offset = request.Offset()? as usize;
                    // Only a live native session may read its own cached input.
                    // Identity failures and poisoned state fail closed to neutral.
                    let requester = args.Session().ok().and_then(|session| {
                        if session.SessionStatus().ok()? != GattSessionStatus::Active {
                            return None;
                        }
                        session.DeviceId().ok()?.Id().ok().map(|id| id.to_string())
                    });
                    let generation = read_revision.load(Ordering::Acquire);
                    let value = read_current
                        .lock()
                        .map(|state| state.value(requester.as_deref(), generation))
                        .unwrap_or_else(|_| hid::neutral(kind));
                    // A revocation while preparing the response must not expose
                    // a payload from the previous transport generation.
                    let value = if generation == read_revision.load(Ordering::Acquire) {
                        value
                    } else {
                        hid::neutral(kind)
                    };
                    match report::read_value(&value, offset) {
                        Ok(bytes) => request.RespondWithValue(&buffer(bytes)?),
                        Err(error) => request.RespondWithProtocolError(error),
                    }
                })();
                deferral.Complete()?;
                result
            })
        }))?;
        let authorization = self.authorization.clone();
        let refresh = self.refresh_signal.clone();
        let subscription_characteristic = characteristic.clone();
        let subscription_token =
            characteristic.SubscribedClientsChanged(&TypedEventHandler::new(move |_, _| {
                callback(|| {
                    authorization.subscription_changed(kind, |peer| {
                        match subscribed_peer(&subscription_characteristic, &peer.id) {
                            Ok(Some((_, current))) => Some(current),
                            Ok(None) => None,
                            Err(error) => {
                                tracing::warn!(?kind, %error, "Selected report subscription unavailable");
                                None
                            }
                        }
                    }, &refresh);
                    tracing::info!(?kind, "HID report subscription changed");
                    Ok(())
                })
            }))?;
        Ok(ReportCharacteristic {
            kind,
            characteristic,
            read_token,
            subscription_token,
            current,
        })
    }

    fn report(&self, kind: hid::ReportKind) -> &ReportCharacteristic {
        self.reports
            .iter()
            .find(|report| report.kind == kind)
            .expect("requested HID report must belong to the published profile")
    }

    fn reset_report_state(&mut self) {
        self.sender.link.end();
        for report in &self.reports {
            report
                .current
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clear();
        }
    }

    fn publish(&mut self) {
        publish_snapshot(
            &self.updates,
            &mut self.state,
            &mut self.manager.borrow_mut(),
        );
    }
    fn fail(&mut self, e: &BackendError) {
        // Revocation during a notification is expected on suspend, reconnect,
        // or input-mode changes. Do not turn cancellation into another fault.
        if matches!(e, BackendError::Stale) {
            self.adopt_generation();
            self.refresh_signal.signal();
            self.configure_sender();
            self.publish();
            return;
        }
        if matches!(e, BackendError::TimedOut) {
            self.adopt_generation();
            self.synced = false;
            self.synced_reports = [false; 3];
            self.state.ready = false;
            if self.startup_restore.borrow().pending() {
                self.startup_restore.borrow_mut().failure(Instant::now());
            } else {
                self.maintenance.failure(Instant::now());
            }
            self.retry_at = Instant::now() + Duration::from_secs(3);
            self.configure_sender();
            self.publish();
            return;
        }
        self.authorization
            .reconcile(|selected| *selected = authorization::Selected::default());
        self.adopt_generation();
        let restoring = self.startup_restore.borrow().pending();
        if restoring {
            self.startup_restore.borrow_mut().failure(Instant::now());
        } else {
            self.maintenance.failure(Instant::now());
        }
        self.synced = false;
        self.synced_reports = [false; 3];
        self.reset_report_state();
        self.state.ready = false;
        self.state.last_error = Some(e.to_string());
        self.state.device_error = Some(DeviceError::ConnectionFailed);
        self.retry_at = Instant::now() + Duration::from_secs(3);
        if restoring || self.maintenance.failures == 1 {
            tracing::error!("{e}; retrying with backoff");
        } else if self.maintenance.failures.is_multiple_of(6) {
            tracing::warn!(
                attempt = self.maintenance.failures,
                "{e}; recovery continues with backoff"
            );
        }
        self.publish();
    }
    fn refresh(&mut self) -> Result<(), BackendError> {
        if !self.startup_restore.borrow().pending() && !self.maintenance.refresh_due(Instant::now())
        {
            return Ok(());
        }
        api("GATT state refresh", self.refresh_native())
    }
    fn refresh_native(&mut self) -> windows::core::Result<()> {
        self.adopt_generation();
        let now = Instant::now();
        let radio_on = self.radio.State()? == RadioState::On;
        self.state.adapter = radio_on;
        let statuses = self
            .providers
            .iter()
            .map(GattServiceProvider::AdvertisementStatus)
            .collect::<windows::core::Result<Vec<_>>>()?;
        let recovery = advertisement_recovery(
            &statuses,
            radio_on,
            self.advertisement_retried,
            now >= self.retry_at,
        );
        self.state.broadcasting = recovery == AdvertisementRecovery::Broadcasting;
        match recovery {
            AdvertisementRecovery::Broadcasting => self.advertisement_retried = false,
            AdvertisementRecovery::Waiting => {}
            AdvertisementRecovery::Retry => {
                for (provider, status) in self.providers.iter().zip(&statuses) {
                    if !advertisement_started(*status) {
                        advertise(provider)?;
                    }
                }
                self.advertisement_retried = true;
                self.retry_at = now + Duration::from_secs(3);
            }
            AdvertisementRecovery::Rebuild => {
                // A provider stuck in Aborted cannot leave that state; make the
                // caller rebuild the service with fresh native objects.
                return Err(windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    "Bluetooth advertisement did not start",
                ));
            }
        }
        let clients = self
            .report(hid::ReportKind::Consumer)
            .characteristic
            .SubscribedClients()?;
        let mut targets = self.connected.clone();
        for target in &mut targets {
            inherit_aliases(target, &self.state.targets);
        }
        let mut subscriber_targets = vec![];
        for client in clients {
            let peer = match native_peer(&client) {
                Ok(peer) => peer,
                Err(error) => {
                    tracing::warn!(%error, "Unreadable discovery subscriber");
                    continue;
                }
            };
            let id = peer.id;
            let updates = self.updates.clone();
            let Metadata { name, pairing, identity } = self.metadata.resolve(&id, Instant::now(), || {
                updates.send_modify(|s| s.activity = TransportActivity::ResolvingDevice);
                let resolving_started = Instant::now();
                tracing::info!("Subscriber device lookup started");
                match BluetoothLEDevice::FromIdAsync(&windows::core::HSTRING::from(&id))
                    .and_then(|p| p.join())
                {
                    Ok(device) => {
                        tracing::info!(
                            elapsed_ms = resolving_started.elapsed().as_millis(),
                            "Subscriber device handle opened"
                        );
                        let name = device
                            .Name()
                            .map(|n| n.to_string())
                            .unwrap_or_else(|e| { tracing::warn!("Subscriber name: {e}"); "Unknown".into() });
                        let pairing = device
                            .DeviceInformation()
                            .and_then(|i| i.Pairing())
                            .and_then(|p| p.IsPaired())
                            .map(|p| if p { Knowledge::Yes } else { Knowledge::No })
                            .unwrap_or_else(|e| { tracing::warn!("Subscriber pairing: {e}"); Knowledge::Unknown });
                        let mut identity = device
                            .DeviceInformation()
                            .and_then(|info| extended_identity(&info))
                            .unwrap_or_else(|e| {
                                tracing::warn!("Subscriber physical identity: {e}");
                                vec![]
                            });
                        if let Ok(address) = device.BluetoothAddress() {
                            add_bluetooth_address(&mut identity, address);
                        }
                        identity.sort();
                        identity.dedup();
                        if let Err(e) = device.Close() { tracing::warn!("Close subscriber metadata handle: {e}"); }
                        tracing::info!(elapsed_ms = resolving_started.elapsed().as_millis(), identity_keys = identity.len(), ?pairing, "Subscriber identity resolved");
                        Metadata { name, pairing, identity }
                    }
                    Err(e) => {
                        tracing::warn!(elapsed_ms = resolving_started.elapsed().as_millis(), error = %e, "Subscriber identity resolution failed");
                        Metadata { name: "Unknown".into(), pairing: Knowledge::Unknown, identity: vec![] }
                    }
                }
            });
            let link = if peer.active {
                Knowledge::Yes
            } else {
                Knowledge::No
            };
            let mut target = Target {
                id,
                name,
                pairing,
                link,
                subscribed: Knowledge::Yes,
                reconnectable: true,
                availability: Availability::Nearby,
                identity,
                ..Default::default()
            };
            // Keep selected endpoint aliases across discovery refreshes, but never stale readiness.
            inherit_aliases(&mut target, &self.state.targets);
            subscriber_targets.push(target.clone());
            taprelay_core::state::upsert_target(&mut targets, target);
        }
        self.metadata
            .retain(|id| subscriber_targets.iter().any(|live| live.id == id));
        let selected_index = self
            .state
            .selected
            .as_ref()
            .and_then(|id| selected_subscriber_index(id, &targets, &subscriber_targets));
        let selected_native_id = selected_index.map(|index| subscriber_targets[index].id.as_str());
        let authorization = self.authorization.clone();
        let (observation, observed_generation) = authorization.reconcile(|selected| {
            let result = (|| -> windows::core::Result<_> {
                let mut clients = [None, None, None];
                let mut peers = [None, None, None];
                let radio_on = if let Some(id) = selected_native_id {
                    for &kind in self.profile.reports() {
                        if let Some((client, peer)) =
                            subscribed_peer(&self.report(kind).characteristic, id)?
                        {
                            clients[kind.index()] = Some(client);
                            peers[kind.index()] = Some(peer);
                        }
                    }
                    // Re-sample under the authorization lock only when binding a transport.
                    self.radio.State()? == RadioState::On
                } else {
                    radio_on
                };
                if self
                    .suspended
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_empty()
                {
                    return Ok((clients, peers, radio_on, false));
                }
                let live_ids = self
                    .report(hid::ReportKind::Consumer)
                    .characteristic
                    .SubscribedClients()?
                    .into_iter()
                    .filter_map(|client| {
                        client
                            .Session()
                            .and_then(|session| session.DeviceId())
                            .and_then(|id| id.Id())
                            .ok()
                            .map(|id| id.to_string())
                    })
                    .collect::<Vec<_>>();
                let mut suspended = self.suspended.lock().unwrap_or_else(|e| e.into_inner());
                suspended.retain(|id| {
                    live_ids.contains(id) || peers[0].as_ref().is_some_and(|peer| &peer.id == id)
                });
                let hid_suspended = peers[0]
                    .as_ref()
                    .is_some_and(|peer| suspended.contains(&peer.id));
                Ok((clients, peers, radio_on, hid_suspended))
            })();
            match &result {
                Ok((_, peers, radio_on, suspended)) => {
                    *selected = authorization::Selected {
                        reports: peers.clone(),
                        radio_on: *radio_on,
                        suspended: *suspended,
                    };
                }
                Err(_) => *selected = authorization::Selected::default(),
            }
            result
        });
        let (next_selected_clients, peers, radio_on, hid_suspended) = observation?;
        let selected_session_active = peers[0].as_ref().is_some_and(|peer| peer.active);
        self.reconcile_sessions(&peers, &next_selected_clients)?;
        // Subscription wrappers are refreshed for delivery without becoming
        // authorization identity. Only native identity/session/status matter.
        self.selected_clients = next_selected_clients;
        self.state.hid_suspended = hid_suspended;
        self.adopt_generation();
        // A callback may have revoked the sampled transport while native
        // handles were being prepared. Never stamp those handles with its new
        // generation; collect fresh evidence on the next worker iteration.
        if self.state.generation != observed_generation {
            self.selected_clients = [None, None, None];
            self.refresh_signal.signal();
            self.configure_sender();
            self.publish();
            return Ok(());
        }

        let previous_selected = self.state.selected_target().cloned();
        if let Some(id) = self.state.selected.clone()
            && !targets.iter().any(|target| target.matches_id(&id))
        {
            let mut target = previous_selected.unwrap_or_else(|| Target {
                id: id.clone(),
                name: "Unknown".into(),
                ..Default::default()
            });
            target.subscribed = Knowledge::No;
            target.link = match &self.session {
                Some((session, _)) if session.DeviceId()?.Id()? == id.as_str() => {
                    if session.SessionStatus()? == GattSessionStatus::Active {
                        Knowledge::Yes
                    } else {
                        Knowledge::No
                    }
                }
                _ => Knowledge::No,
            };
            target.availability = Availability::Unavailable;
            targets.push(target);
        }
        apply_paired_names(&mut targets, &self.connected);
        targets.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        self.state.targets = targets;
        let report_active = peers.map(|peer| peer.is_some_and(|peer| peer.active));
        for (index, active) in report_active.into_iter().enumerate() {
            if !active {
                self.synced_reports[index] = false;
            }
        }
        let available = radio_on
            && !self.state.hid_suspended
            && selected_session_active
            && self.selected_clients[0].is_some();
        if !available {
            self.synced = false;
            self.synced_reports = [false; 3];
        }
        self.state.ready = available
            && self.synced_reports[0]
            && self.state.generation == self.revision.load(Ordering::Acquire);
        self.state.activity = TransportActivity::Idle;
        self.publish();
        if available
            && self.sender.link.epoch() == 0
            && maintenance::needs_synchronization(&report_active, &self.synced_reports)
            && (if self.startup_restore.borrow().pending() {
                self.startup_restore.borrow().due(Instant::now())
            } else {
                self.maintenance.due(Instant::now()) && Instant::now() >= self.retry_at
            })
        {
            if self.startup_restore.borrow().pending() {
                self.startup_restore.borrow_mut().started();
            }
            let revision = self.revision.load(Ordering::Acquire);
            let recovering = !self.synced || self.maintenance.failures > 0;
            let mut failed = None;
            for (index, kind) in hid::ReportKind::ALL.into_iter().enumerate() {
                if !report_active[index] || self.synced_reports[index] {
                    continue;
                }
                let Some(report_client) = self.selected_clients[index].clone() else {
                    self.synced_reports[index] = false;
                    continue;
                };
                match self.sender.notify(
                    kind,
                    self.synced_reports[index],
                    self.endpoint(kind, &report_client),
                ) {
                    Ok(()) => {
                        self.synced_reports[index] =
                            revision == self.revision.load(Ordering::Acquire);
                    }
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = failed {
                self.fail(&error);
            } else if self.synced_reports[0] && revision == self.revision.load(Ordering::Acquire) {
                self.synced = true;
                self.maintenance.success(Instant::now());
                self.state.last_error = None;
                self.state.device_error = None;
                if recovering {
                    tracing::info!("Media HID report synchronization completed");
                }
            } else {
                self.synced = false;
            }
        }
        self.state.ready = available
            && self.synced_reports[0]
            && self.state.generation == self.revision.load(Ordering::Acquire);
        self.configure_sender();
        self.publish();
        Ok(())
    }
    fn endpoint(&self, kind: hid::ReportKind, client: &GattSubscribedClient) -> sender::Endpoint {
        let report = self.report(kind);
        sender::Endpoint {
            characteristic: report.characteristic.clone(),
            client: client.clone(),
            generation: self.state.generation,
            current: report.current.clone(),
        }
    }

    fn configure_sender(&self) {
        let endpoints = std::array::from_fn(|index| {
            self.selected_clients[index]
                .as_ref()
                .map(|client| self.endpoint(hid::ReportKind::ALL[index], client))
        });
        self.sender.configure(
            self.state.generation,
            endpoints,
            self.state.ready && self.synced_reports.iter().all(|synced| *synced),
            self.link_device
                .as_ref()
                .and_then(|device| device.GetConnectionParameters().ok())
                .and_then(|parameters| parameters.ConnectionInterval().ok())
                .filter(|interval| *interval != 0)
                .map(|interval| Duration::from_micros(u64::from(interval) * 1250)),
        );
    }
}

impl Server {
    fn adopt_generation(&mut self) {
        let revision = self.revision.load(Ordering::Acquire);
        if revision != self.state.generation {
            self.state.generation = revision;
            self.generation_started = Instant::now();
            self.synced = false;
            self.synced_reports = [false; 3];
            self.state.ready = false;
            self.reset_report_state();
        }
    }

    fn watch_session(&self, session: &GattSession) -> windows::core::Result<i64> {
        let authorization = self.authorization.clone();
        let refresh = self.refresh_signal.clone();
        let observed = session.clone();
        let token = session.SessionStatusChanged(&TypedEventHandler::<
            GattSession,
            GattSessionStatusChangedEventArgs,
        >::new(move |_, args| {
            callback(|| {
                authorization.session_event(
                    &observed,
                    args.as_ref()
                        .and_then(|args| args.Status().ok())
                        .is_some_and(|status| status == GattSessionStatus::Active),
                    &refresh,
                );
                Ok(())
            })
        }))?;
        // Close the observation-to-handler-registration window before delivery.
        self.authorization.session_changed(
            session,
            || {
                session
                    .SessionStatus()
                    .is_ok_and(|status| status == GattSessionStatus::Active)
            },
            &self.refresh_signal,
        );
        Ok(token)
    }

    fn reconcile_sessions(
        &mut self,
        peers: &[Option<authorization::Peer<GattSession>>; 3],
        clients: &[Option<GattSubscribedClient>; 3],
    ) -> windows::core::Result<()> {
        let consumer = peers[0].as_ref().map(|peer| &peer.session);
        if self.session.as_ref().map(|(session, _)| session) != consumer {
            self.release_maintenance();
            if let Some((session, token)) = self.session.take()
                && let Err(error) = session.RemoveSessionStatusChanged(token)
            {
                tracing::debug!(%error, "Retired GATT session handler cleanup failed");
            }
            if let Some(session) = consumer {
                let started = Instant::now();
                tracing::info!("Selected Bluetooth link lookup started");
                let device = session
                    .DeviceId()
                    .and_then(|id| id.Id())
                    .and_then(|id| BluetoothLEDevice::FromIdAsync(&id))
                    .and_then(|operation| operation.join());
                match &device {
                    Ok(_) => tracing::info!(
                        elapsed_ms = started.elapsed().as_millis(),
                        "Selected Bluetooth link opened"
                    ),
                    Err(error) => {
                        tracing::warn!(elapsed_ms = started.elapsed().as_millis(), %error, "Selected Bluetooth link lookup failed")
                    }
                }
                self.link_device = device.ok();
                if let Some(client) = &clients[0] {
                    self.enable_connection_maintenance(client);
                }
                self.session = Some((session.clone(), self.watch_session(session)?));
            }
        }
        let mut additional = vec![];
        for peer in peers.iter().skip(1).flatten() {
            if Some(&peer.session) != consumer && !additional.contains(&peer.session) {
                additional.push(peer.session.clone());
            }
        }
        let mut retained = vec![];
        for (session, token) in self.report_sessions.drain(..) {
            if additional.contains(&session) {
                retained.push((session, token));
            } else {
                if let Err(error) = session.RemoveSessionStatusChanged(token) {
                    tracing::debug!(%error, "Retired report session handler cleanup failed");
                }
            }
        }
        self.report_sessions = retained;
        for session in additional {
            if !self
                .report_sessions
                .iter()
                .any(|(existing, _)| existing == &session)
            {
                let token = self.watch_session(&session)?;
                self.report_sessions.push((session, token));
            }
        }
        Ok(())
    }

    fn release_maintenance(&mut self) {
        self.link_device = None;
        if let Some(session) = self.maintained_session.take()
            && let Err(e) = session.SetMaintainConnection(false)
        {
            tracing::warn!("Release native GATT connection maintenance: {e}");
        }
    }
    fn enable_connection_maintenance(&mut self, client: &GattSubscribedClient) {
        let Ok(session) = client.Session() else {
            return;
        };
        match session.CanMaintainConnection() {
            Ok(true) => match session.MaintainConnection() {
                Ok(false) => match session.SetMaintainConnection(true) {
                    Ok(()) => {
                        self.maintained_session = Some(session);
                        tracing::info!("Native GATT connection maintenance enabled");
                    }
                    Err(e) => tracing::warn!("Native GATT connection maintenance failed: {e}"),
                },
                Ok(true) => {
                    self.maintained_session = Some(session);
                    tracing::info!("Native GATT connection maintenance already enabled");
                }
                Err(e) => tracing::warn!("Read native connection maintenance: {e}"),
            },
            Ok(false) => {
                tracing::info!("Native GATT connection maintenance unsupported for this session")
            }
            Err(e) => tracing::warn!("Inspect native connection maintenance: {e}"),
        }
    }
    fn try_startup_restore(&mut self) {
        let selected = self.startup_restore.borrow().candidate(
            &self.state,
            &self
                .suspended
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            Instant::now(),
        );
        let Some(selected) = selected else {
            return;
        };
        if !self
            .manager
            .borrow_mut()
            .connect(&self.state, selected.clone(), Instant::now())
        {
            return;
        }
        self.startup_restore.borrow_mut().started();
        if let Err(error) = self.select(Some(selected)) {
            self.state.selected = None;
            self.manager.borrow_mut().disconnect();
            self.fail(&error);
        }
    }
    fn select(&mut self, target: Option<String>) -> Result<(), BackendError> {
        tracing::info!(device_id = ?target, "Selected HID receiver changed");
        // Revoke old cached input before changing receiver ownership.
        self.revision.fetch_add(1, Ordering::AcqRel);
        self.authorization
            .reconcile(|selected| *selected = authorization::Selected::default());
        self.state.selected = target;
        self.state.ready = false;
        self.release_maintenance();
        self.metadata.clear();
        if let Some((session, token)) = self.session.take() {
            api(
                "RemoveSessionStatusChanged",
                session.RemoveSessionStatusChanged(token),
            )?;
        }
        for (session, token) in self.report_sessions.drain(..) {
            api(
                "RemoveSessionStatusChanged",
                session.RemoveSessionStatusChanged(token),
            )?;
        }
        self.selected_clients = std::array::from_fn(|_| None);
        self.reset_report_state();
        self.maintenance = maintenance::Maintenance::new(Instant::now());
        self.synced = false;
        self.publish();
        Ok(())
    }
    fn send(&mut self, command: QueuedCommand) -> Result<(), BackendError> {
        self.refresh()?;
        if !command.valid(
            self.state.selected.as_deref(),
            self.revision.load(Ordering::Acquire),
            self.state.ready,
            Instant::now(),
            self.generation_started,
        ) {
            tracing::warn!("Command dropped: expired, disconnected, changed target or not ready");
            return Err(BackendError::Stale);
        }
        let target = self.selected_clients[0]
            .clone()
            .ok_or_else(|| BackendError::Unavailable("No selected subscriber".into()))?;
        let result = self.sender.media(
            command.action,
            command.phase,
            command.created,
            self.endpoint(hid::ReportKind::Consumer, &target),
        );
        if result.is_ok() {
            self.maintenance.success(Instant::now());
        }
        result
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.sender.link.end();
        for (index, kind) in hid::ReportKind::ALL.into_iter().enumerate() {
            if let Some(client) = self.selected_clients[index].as_ref()
                && let Err(error) = self.sender.notify(kind, false, self.endpoint(kind, client))
            {
                tracing::warn!(?kind, ?error, "HID release before service teardown failed");
            }
        }
        if let Err(error) = self.sender.detach() {
            tracing::error!(?error, "HID endpoint teardown failed");
        }
        self.release_maintenance();
        for (session, token) in self.report_sessions.drain(..) {
            if let Err(e) = session.RemoveSessionStatusChanged(token) {
                tracing::warn!("Remove GATT callback: {e}");
            }
        }
        if let Some((s, t)) = self.session.take() {
            if let Err(e) = s.RemoveSessionStatusChanged(t) {
                tracing::warn!("Remove GATT callback: {e}");
            }
            if let Err(e) = s.Close() {
                tracing::warn!("Close GATT session: {e}");
            }
        }
        if let Some(t) = self.radio_token.take()
            && let Err(e) = self.radio.RemoveStateChanged(t)
        {
            tracing::warn!("Remove GATT callback: {e}");
        }
        for report in &self.reports {
            if let Err(e) = report.characteristic.RemoveReadRequested(report.read_token) {
                tracing::warn!("Remove GATT callback: {e}");
            }
            if let Err(e) = report
                .characteristic
                .RemoveSubscribedClientsChanged(report.subscription_token)
            {
                tracing::warn!("Remove GATT callback: {e}");
            }
        }
        if let (Some(c), Some(t)) = (&self.protocol, self.protocol_token)
            && let Err(e) = c.RemoveWriteRequested(t)
        {
            tracing::warn!("Remove GATT callback: {e}");
        }
        if let (Some(c), Some(t)) = (&self.control, self.write_token)
            && let Err(e) = c.RemoveWriteRequested(t)
        {
            tracing::warn!("Remove GATT callback: {e}");
        }
        for (p, token) in self.providers.iter().zip(&self.advertisement_tokens) {
            if let Err(e) = p.RemoveAdvertisementStatusChanged(*token) {
                tracing::warn!("Remove GATT callback: {e}");
            }
        }
        for p in &self.providers {
            if let Err(e) = p.StopAdvertising() {
                tracing::error!("StopAdvertising: {e}");
            }
        }
        tracing::info!("GATT cleanup attempted; individual failures are reported above");
    }
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum AdvertisementRecovery {
    Broadcasting,
    Waiting,
    Retry,
    Rebuild,
}

fn advertisement_started(status: GattServiceProviderAdvertisementStatus) -> bool {
    matches!(
        status,
        GattServiceProviderAdvertisementStatus::Started
            | GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData
    )
}

fn advertisement_recovery(
    statuses: &[GattServiceProviderAdvertisementStatus],
    radio_on: bool,
    retried: bool,
    retry_due: bool,
) -> AdvertisementRecovery {
    if statuses.iter().all(|status| advertisement_started(*status)) {
        return AdvertisementRecovery::Broadcasting;
    }
    if !radio_on || !retry_due {
        return AdvertisementRecovery::Waiting;
    }
    if retried {
        AdvertisementRecovery::Rebuild
    } else {
        AdvertisementRecovery::Retry
    }
}

fn advertise(p: &GattServiceProvider) -> windows::core::Result<()> {
    let a = GattServiceProviderAdvertisingParameters::new()?;
    a.SetIsConnectable(true)?;
    a.SetIsDiscoverable(true)?;
    p.StartAdvertisingWithParameters(&a)
}
fn characteristic(
    p: &GattServiceProvider,
    id: u16,
    properties: GattCharacteristicProperties,
    value: Option<&[u8]>,
) -> windows::core::Result<GattLocalCharacteristic> {
    let params = GattLocalCharacteristicParameters::new()?;
    params.SetCharacteristicProperties(properties)?;
    params.SetReadProtectionLevel(GattProtectionLevel::EncryptionRequired)?;
    params.SetWriteProtectionLevel(GattProtectionLevel::EncryptionRequired)?;
    if let Some(v) = value {
        params.SetStaticValue(&buffer(v)?)?;
    }
    let r = p
        .Service()?
        .CreateCharacteristicAsync(uuid(id), &params)?
        .join()?;
    if r.Error()? != BluetoothError::Success {
        return Err(windows::core::Error::new(
            windows::core::HRESULT(0x80004005u32 as i32),
            format!("Characteristic {id:04x}: {:?}", r.Error()?),
        ));
    }
    r.Characteristic()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_restore_requires_same_active_unsuspended_subscriber() {
        let remembered = Target {
            id: "old-endpoint".into(),
            name: "Same name".into(),
            identity: vec!["container:remembered".into()],
            ..Default::default()
        };
        let unrelated = Target {
            id: "unrelated".into(),
            name: "Same name".into(),
            link: Knowledge::Yes,
            subscribed: Knowledge::Yes,
            ..Default::default()
        };
        let subscriber = Target {
            id: "live-endpoint".into(),
            identity: remembered.identity.clone(),
            link: Knowledge::Yes,
            subscribed: Knowledge::Yes,
            ..Default::default()
        };
        let mut suspended = BTreeSet::new();
        assert_eq!(
            startup_restore_candidate(
                &remembered,
                &[unrelated.clone(), subscriber.clone()],
                &suspended
            )
            .as_deref(),
            Some("live-endpoint")
        );
        suspended.insert(subscriber.id.clone());
        assert!(
            startup_restore_candidate(&remembered, std::slice::from_ref(&subscriber), &suspended)
                .is_none()
        );
        suspended.clear();
        let inactive = Target {
            link: Knowledge::No,
            ..subscriber
        };
        assert!(
            startup_restore_candidate(&remembered, &[unrelated, inactive], &suspended).is_none()
        );
    }

    #[test]
    fn idle_subscriber_refresh_keeps_aliases_stable_without_a_watcher_row() {
        let target = Target {
            id: "live".into(),
            identity: vec!["same-device".into()],
            ..Default::default()
        };
        let mut previous = Target {
            id: "old".into(),
            ..target.clone()
        };
        for _ in 0..3 {
            let mut refreshed = target.clone();
            inherit_aliases(&mut refreshed, &[previous]);
            assert_eq!(refreshed.aliases, ["old"]);
            previous = refreshed;
        }
    }

    #[test]
    fn resuming_one_peer_preserves_other_suspensions_and_clears_the_last() {
        let suspended = Mutex::new(BTreeSet::new());
        record_hid_suspend(&suspended, "first".into(), true);
        record_hid_suspend(&suspended, "second".into(), true);
        record_hid_suspend(&suspended, "first".into(), false);
        assert_eq!(
            *suspended.lock().unwrap(),
            BTreeSet::from(["second".into()])
        );
        record_hid_suspend(&suspended, "second".into(), false);
        assert!(suspended.lock().unwrap().is_empty());
    }

    #[test]
    fn tap_publications_keep_ready_connection_consistent() {
        use taprelay_core::devices::Connection;
        let target = Target {
            id: "ipad".into(),
            pairing: Knowledge::Yes,
            subscribed: Knowledge::Yes,
            ..Default::default()
        };
        let mut state = Snapshot {
            adapter_state: AdapterState::Available,
            selected: Some(target.id.clone()),
            targets: vec![target],
            ..Default::default()
        };
        let (updates, received) = watch::channel(Snapshot::default());
        let mut manager = Coordinator::default();
        manager.connect(&state, "ipad".into(), Instant::now());
        state.ready = true;
        // refresh() rebuilds native targets before notify() publishes Sending.
        for activity in [
            TransportActivity::Idle,
            TransportActivity::Sending,
            TransportActivity::Idle,
        ] {
            state.activity = activity;
            state.targets[0].connection = Connection::Disconnected;
            publish_snapshot(&updates, &mut state, &mut manager);
            assert!(received.borrow().ready);
            assert_eq!(
                received.borrow().selected_target().unwrap().connection,
                Connection::Connected,
                "ready Tap publication must not say paired/disconnected"
            );
        }
        state.ready = false;
        state.device_error = Some(DeviceError::ConnectionFailed);
        publish_snapshot(&updates, &mut state, &mut manager);
        assert!(!received.borrow().ready);
        assert_eq!(
            received.borrow().selected_target().unwrap().connection,
            Connection::Failed
        );
        state.adapter_state = AdapterState::Disabled;
        publish_snapshot(&updates, &mut state, &mut manager);
        assert_eq!(
            received.borrow().selected_target().unwrap().connection,
            Connection::Disconnected
        );
    }

    #[test]
    fn discovery_link_cannot_make_inactive_hid_session_sendable() {
        let discovery = Target {
            id: "discovery".into(),
            identity: vec!["same-device".into()],
            link: Knowledge::Yes,
            ..Default::default()
        };
        let mut subscriber = Target {
            id: "session".into(),
            identity: discovery.identity.clone(),
            link: Knowledge::No,
            subscribed: Knowledge::Yes,
            ..Default::default()
        };
        let mut merged = vec![discovery];
        taprelay_core::state::upsert_target(&mut merged, subscriber.clone());
        let index = selected_subscriber_index("discovery", &merged, &[subscriber.clone()]);
        assert_eq!(index, Some(0));
        assert_eq!(merged[0].link, Knowledge::Yes);
        assert!(!active_subscriber(index.map(|_| &subscriber)));
        // Repeated inactive polls must remain blocked even without an old client.
        assert!(!active_subscriber(Some(&subscriber)));
        assert!(!active_subscriber(None));
        subscriber.link = Knowledge::Yes;
        assert!(active_subscriber(Some(&subscriber)));
    }

    #[test]
    fn selected_subscriber_can_be_reached_through_an_endpoint_alias() {
        let selected = Target {
            id: "aep-endpoint".into(),
            aliases: vec!["gatt-session".into()],
            ..Default::default()
        };
        let subscriber = Target {
            id: "gatt-session".into(),
            ..Default::default()
        };
        assert_eq!(
            selected_subscriber_index(
                "aep-endpoint",
                std::slice::from_ref(&selected),
                std::slice::from_ref(&subscriber),
            ),
            Some(0)
        );
    }

    #[test]
    fn report_host_profile_avoids_restricted_identity_service_and_exposes_protocol_mode() {
        assert!(!ADVERTISED_SERVICES.contains(&0x180a));
        assert!(HID_CHARACTERISTICS.contains(&PROTOCOL_MODE_CHARACTERISTIC));
        assert_eq!(PROTOCOL_MODE, [1]);
    }

    #[test]
    fn advertisement_recovery_retries_aborted_battery_while_hid_is_started() {
        let statuses = [
            GattServiceProviderAdvertisementStatus::Started,
            GattServiceProviderAdvertisementStatus::Aborted,
        ];
        assert_eq!(
            advertisement_recovery(&statuses, true, false, true),
            AdvertisementRecovery::Retry
        );
    }

    #[test]
    fn advertisement_recovery_rebuilds_after_a_retry_also_failed() {
        let statuses = [
            GattServiceProviderAdvertisementStatus::Started,
            GattServiceProviderAdvertisementStatus::Aborted,
        ];
        assert_eq!(
            advertisement_recovery(&statuses, true, true, true),
            AdvertisementRecovery::Rebuild
        );
    }

    #[test]
    fn advertisement_recovery_waits_while_retry_is_not_due_or_radio_is_off() {
        let statuses = [
            GattServiceProviderAdvertisementStatus::Started,
            GattServiceProviderAdvertisementStatus::Aborted,
        ];
        assert_eq!(
            advertisement_recovery(&statuses, true, false, false),
            AdvertisementRecovery::Waiting
        );
        assert_eq!(
            advertisement_recovery(&statuses, false, true, true),
            AdvertisementRecovery::Waiting
        );
    }

    #[test]
    fn advertisement_recovery_broadcasts_only_when_every_provider_started() {
        let statuses = [
            GattServiceProviderAdvertisementStatus::Started,
            GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData,
        ];
        assert_eq!(
            advertisement_recovery(&statuses, true, false, true),
            AdvertisementRecovery::Broadcasting
        );
    }
}
