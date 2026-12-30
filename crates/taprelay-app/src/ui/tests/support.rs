use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use crate::{
    config::{Config, Geometry, Language, Theme},
    platform::Transport,
    presenter::{
        controller::{Controller, Shell},
        presentation::Presentation,
    },
    runtime::{CaptureCancelRect, Runtime, worker::RuntimeHandle},
    ui::app::{HeadlessHandle, headless_app_with},
};
use nsh_core::{Command, LiveRegion, MountItem, NodeId, Points, prelude::*};
use nsh_engine::{Clock, EngineConfig, Idiom, Os};
use nsh_testing::Headless;
use taprelay_core::function::FunctionId;

pub(super) mod receiver;

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

pub(super) struct TempConfigDir(pub(super) PathBuf);

impl TempConfigDir {
    pub(super) fn new() -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("taprelay-ui-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp test directory");
        Self(dir)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempConfigDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) struct TestSession {
    pub(super) app: Headless,
    pub(super) handle: HeadlessHandle,
    pub(super) folder: TempConfigDir,
}

impl TestSession {
    #[allow(dead_code)]
    pub(super) fn path(&self) -> &Path {
        self.folder.path()
    }

    pub(super) fn pump(&mut self) {
        self.handle.update(true, |controller, _| {
            controller.runtime.poll();
        });
        self.app.run_for(Duration::ZERO).unwrap();
    }

    pub(super) fn settle(&mut self) {
        self.wait_until(|controller, _| !controller.runtime.busy());
    }

    pub(super) fn hook_center(&mut self, selector: &str) -> (i32, i32) {
        let bounds = self.app.screen().layout(selector).unwrap().unwrap().bounds;
        let window = self.app.window_state("main").unwrap().unwrap();
        let origin = window.content_bounds.origin;
        let rect = CaptureCancelRect::for_window_client_points(
            (origin.x.0, origin.y.0),
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
            window.scale_factor,
        );
        ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2)
    }

    pub(super) fn click_at_hook_point(&mut self, (x, y): (i32, i32)) {
        self.handle.update(false, move |controller, _| {
            controller.runtime.headless_left_click(x, y).unwrap();
        });
        self.settle();
    }

    pub(super) fn wait_until(
        &mut self,
        done: impl Fn(&Controller, &Presentation) -> bool + Send + Sync + 'static,
    ) {
        let done = Arc::new(done);
        let deadline = Instant::now() + Duration::from_secs(3);

        loop {
            let check = done.clone();
            let finished = self.handle.update(true, move |controller, ui| {
                controller.runtime.poll();
                controller.sync(ui);
                let finished = check(controller, ui);
                if !finished && !controller.runtime.busy() {
                    controller.runtime.tick();
                }
                finished
            });
            self.app.run_for(Duration::ZERO).unwrap();
            if finished {
                self.pump();
                break;
            }
            assert!(Instant::now() < deadline, "worker did not settle");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn default_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::MacOs
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn default_test_config() -> Config {
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    config.wizard.dismissed = true;
    config
        .functions
        .get_mut(&FunctionId::MediaPlayPause)
        .unwrap()
        .enabled = true;
    config
}

pub(super) fn open() -> TestSession {
    let geometry = Geometry::default();
    open_sized(geometry.width, geometry.height)
}

pub(super) fn open_with_os(os: Os) -> TestSession {
    let geometry = Geometry::default();
    open_with_config_on_os(
        geometry.width,
        geometry.height,
        default_test_config(),
        None,
        os,
    )
}

pub(super) fn open_sized(width: f32, height: f32) -> TestSession {
    open_with_transport(width, height, None)
}

pub(super) fn open_with_transport(
    width: f32,
    height: f32,
    transport: Option<Box<dyn Transport + Send>>,
) -> TestSession {
    open_with_config(width, height, default_test_config(), transport)
}

pub(super) fn open_with_config(
    width: f32,
    height: f32,
    config: Config,
    transport: Option<Box<dyn Transport + Send>>,
) -> TestSession {
    open_with_config_on_os(width, height, config, transport, default_os())
}

fn open_with_config_on_os(
    width: f32,
    height: f32,
    mut config: Config,
    transport: Option<Box<dyn Transport + Send>>,
    os: Os,
) -> TestSession {
    config.options.theme = Theme::Light;
    let folder = TempConfigDir::new();
    let config_path = folder.path().join("config.json");
    let geometry = Geometry {
        width,
        height,
        ..config.window
    };
    open_controller_with_os(width, height, os, folder, move || {
        let runtime = RuntimeHandle::spawn(
            config,
            move |config| {
                let mut runtime = Runtime::new(config);
                runtime.state.adapter = true;
                runtime.state.peripheral = true;
                runtime.state.service = true;
                runtime.state.broadcasting = true;
                if let Some(transport) = transport {
                    runtime.set_headless_transport(transport);
                }
                runtime.headless_tick();
                runtime
            },
            Runtime::headless_tick,
            64,
        )
        .unwrap();
        let mut controller = Controller::new(
            runtime,
            config_path,
            None,
            Shell::Headless {
                autostart: false,
                foreground: true,
                running_apps: Vec::new(),
                notifications: Default::default(),
                bluetooth_settings_opened: false,
                login_status: None,
                login_settings_opened: false,
                notification_permission: Default::default(),
                notification_settings_opened: false,
            },
            Default::default(),
            None,
        )
        .unwrap();
        controller.hidden = false;
        controller.startup_pending = false;
        controller.passed = true;
        (controller, geometry)
    })
}

pub(super) fn open_controller_with(
    width: f32,
    height: f32,
    folder: TempConfigDir,
    make: impl FnOnce() -> (Controller, Geometry) + Send + 'static,
) -> TestSession {
    open_controller_with_os(width, height, default_os(), folder, make)
}

fn open_controller_with_os(
    width: f32,
    height: f32,
    os: Os,
    folder: TempConfigDir,
    make: impl FnOnce() -> (Controller, Geometry) + Send + 'static,
) -> TestSession {
    let viewport = Size::new(
        px(width.max(Geometry::MIN_WIDTH)),
        px(height.max(Geometry::MIN_HEIGHT)),
    );
    let (root, handle) = headless_app_with(move || {
        let (controller, mut geometry) = make();
        geometry.width = width;
        geometry.height = height;
        (controller, geometry)
    });
    let mut engine_config = EngineConfig::new(root);
    engine_config.viewport = viewport;
    engine_config.clock = Clock::manual(SystemTime::UNIX_EPOCH);
    engine_config.environment.os = os;
    engine_config.environment.idiom = Idiom::Desktop;
    engine_config.environment.file_requests = true;
    engine_config.environment.keyboard_cues = Some(true);

    let mut app = Headless::start(engine_config).expect("headless TapRelay NSH app must start");
    app.first_render()
        .expect("initial headless render must succeed");
    handle.update(false, |controller, ui| {
        if controller.fatal.is_none() && controller.passed {
            ui.mode = 2;
        }
    });
    app.run_for(Duration::ZERO)
        .expect("initial mode update must flush");

    TestSession {
        app,
        handle,
        folder,
    }
}

#[derive(Default)]
pub(super) struct FocusTracker {
    pub(super) ring_nodes: HashSet<NodeId>,
    pub(super) last_focus_command: Option<NodeId>,
    pub(super) live_regions: HashMap<NodeId, LiveRegion>,
}

pub(super) fn attach_focus_tracker(session: &mut TestSession) -> Arc<Mutex<FocusTracker>> {
    session
        .app
        .set_environment("keyboardCues", |env| env.keyboard_cues = Some(true))
        .unwrap();
    let tracker = Arc::new(Mutex::new(FocusTracker::default()));
    let observed = tracker.clone();
    session.app.observe(move |_, batch| {
        let mut state = observed.lock().unwrap_or_else(|e| e.into_inner());
        for item in &batch.items {
            match item {
                MountItem::ViewStyle { id, style } => {
                    let has_ring = style.effects.as_ref().is_some_and(|effects| {
                        effects.box_shadows.iter().any(|shadow| {
                            shadow.spread > Points::ZERO
                                && shadow.blur == Points::ZERO
                                && !shadow.color.is_transparent()
                        })
                    });
                    if has_ring {
                        state.ring_nodes.insert(*id);
                    } else {
                        state.ring_nodes.remove(id);
                    }
                }
                MountItem::ViewProps { id, props } => {
                    state
                        .live_regions
                        .insert(*id, props.accessibility.live_region);
                }
                MountItem::Command {
                    id,
                    command: Command::Focus | Command::FocusInPlace,
                } => {
                    state.last_focus_command = Some(*id);
                }
                MountItem::Command {
                    id,
                    command: Command::Blur,
                } => {
                    if state.last_focus_command == Some(*id) {
                        state.last_focus_command = None;
                    }
                }
                MountItem::Remove { id } | MountItem::Delete { id } => {
                    state.ring_nodes.remove(id);
                    state.live_regions.remove(id);
                    if state.last_focus_command == Some(*id) {
                        state.last_focus_command = None;
                    }
                }
                _ => {}
            }
        }
    });
    tracker
}

pub(super) fn focused_node(
    session: &TestSession,
    tracker: &Arc<Mutex<FocusTracker>>,
) -> Option<NodeId> {
    let live: HashSet<NodeId> = session
        .app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter(|node| !node.hidden)
        .map(|node| node.id)
        .collect();
    let mut state = tracker.lock().unwrap_or_else(|e| e.into_inner());
    state.ring_nodes.retain(|id| live.contains(id));
    state
        .ring_nodes
        .iter()
        .copied()
        .next()
        .or_else(|| state.last_focus_command.filter(|id| live.contains(id)))
}

#[derive(Clone, Default)]
pub(super) struct FocusObserver {
    ringed: Arc<Mutex<HashSet<NodeId>>>,
}

impl FocusObserver {
    pub(super) fn install(app: &mut Headless) -> Self {
        let ringed = Arc::new(Mutex::new(HashSet::new()));
        let tracked = ringed.clone();
        app.observe(move |_, batch| {
            let mut active = tracked.lock().unwrap_or_else(|e| e.into_inner());
            for item in &batch.items {
                match item {
                    MountItem::ViewStyle { id, style } => {
                        let has_ring = style.effects.as_ref().is_some_and(|effects| {
                            effects.box_shadows.iter().any(|shadow| {
                                shadow.is_visible()
                                    && shadow.blur == Points::ZERO
                                    && shadow.spread.0 >= 1.5
                            })
                        });
                        if has_ring {
                            active.insert(*id);
                        } else {
                            active.remove(id);
                        }
                    }
                    MountItem::Remove { id } | MountItem::Delete { id } => {
                        active.remove(id);
                    }
                    _ => {}
                }
            }
        });
        Self { ringed }
    }

    pub(super) fn is_focused(&self, app: &Headless, test_id: &str) -> bool {
        let active = self.ringed.lock().unwrap_or_else(|e| e.into_inner());
        app.screen()
            .layout_nodes()
            .into_iter()
            .any(|node| node.test_id.as_deref() == Some(test_id) && active.contains(&node.id))
    }

    pub(super) fn tab_to(&self, app: &mut Headless, test_id: &str, max_steps: usize) {
        for _ in 0..max_steps {
            if self.is_focused(app, test_id) {
                break;
            }
            app.press_key("tab").unwrap();
        }
        assert!(
            self.is_focused(app, test_id),
            "Tab did not reach `{test_id}` within {max_steps} steps"
        );
    }
}
