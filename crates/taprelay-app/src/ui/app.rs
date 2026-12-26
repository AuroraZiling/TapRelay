use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    task::{Context, Poll, Waker},
    time::Duration,
};

use crate::{
    config::Geometry,
    platform::desktop::{self, DesktopProxy, MainThreadDispatcher},
    presenter::{
        PreGui,
        action::Action,
        controller::{Controller, Shell},
        presentation::Presentation,
    },
};
use nsh_core::{
    desktop::QuitMode,
    element::{
        AnyValue, Children, Component, NoEvent, PropError, PropSpec, Props, Root, Scope, Slot,
        TsTypes,
        desktop::{on_app_quit, on_quit_request, on_reopen, quit, set_quit_mode},
    },
    prelude::*,
};

use super::context::{UiCommand, UiContext};

#[component]
pub fn EmptyRoot() -> impl IntoElement {
    view()
}

struct SendHeadless {
    controller: Controller,
    geometry: Geometry,
}

impl SendHeadless {
    fn new(controller: Controller, geometry: Geometry) -> Self {
        assert!(
            !matches!(controller.desktop, Shell::Native(_)),
            "headless_root requires Shell::Headless or Shell::Proxy, not Shell::Native"
        );
        assert!(
            Rc::strong_count(&controller.foreground_app_icons) == 1
                && Rc::weak_count(&controller.foreground_app_icons) == 0,
            "Controller.foreground_app_icons must not have aliased Rc clones before moving to the engine thread"
        );
        Self {
            controller,
            geometry,
        }
    }
}

// SAFETY: `SendHeadless::new` verifies that `controller.desktop` holds no UI-thread `Shell::Native`
// handle and that the sole `!Send` field (`Rc<RefCell<ForegroundAppIcons>>`) has unique ownership
// (`strong_count == 1 && weak_count == 0`), so no reference remains on the constructing thread when
// ownership transfers once into the NSH engine thread.
unsafe impl Send for SendHeadless {}

type HandleJob = Box<dyn FnOnce(&UiContext) + Send>;

#[derive(Default)]
struct HandleInner {
    queue: VecDeque<HandleJob>,
    waker: Option<Waker>,
    closed: bool,
}

#[derive(Clone, Default)]
pub struct HeadlessHandle {
    inner: Arc<Mutex<HandleInner>>,
}

impl HeadlessHandle {
    fn new() -> Self {
        Self::default()
    }

    pub fn with<R: Send + 'static>(&self, f: impl FnOnce(&UiContext) -> R + Send + 'static) -> R {
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                !inner.closed,
                "HeadlessHandle used after NSH engine stopped"
            );
            inner.queue.push_back(Box::new(move |ctx| {
                let _ = tx.send(f(ctx));
            }));
            if let Some(waker) = inner.waker.take() {
                waker.wake();
            }
        }
        rx.recv()
            .expect("NSH engine stopped while executing HeadlessHandle closure")
    }

    pub fn read<R: Send + 'static>(
        &self,
        f: impl FnOnce(&Controller, Presentation) -> R + Send + 'static,
    ) -> R {
        self.with(move |ctx| {
            let ui = ctx.ui.get_untracked();
            ctx.with_controller(|controller| f(controller, ui))
        })
    }

    pub fn update<R: Send + 'static>(
        &self,
        resync: bool,
        f: impl FnOnce(&mut Controller, &mut Presentation) -> R + Send + 'static,
    ) -> R {
        self.with(move |ctx| ctx.update_controller(resync, f))
    }

    pub fn dispatch(&self, cmd: UiCommand) {
        self.with(move |ctx| ctx.dispatch(cmd));
    }
}

struct HandlePump {
    inner: Arc<Mutex<HandleInner>>,
    ctx: UiContext,
}

impl Future for HandlePump {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        loop {
            let next = {
                let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if inner.closed {
                    return Poll::Ready(());
                }
                match inner.queue.pop_front() {
                    Some(job) => Some(job),
                    None => {
                        inner.waker = Some(cx.waker().clone());
                        None
                    }
                }
            };
            match next {
                Some(job) => job(&self.ctx),
                None => return Poll::Pending,
            }
        }
    }
}

type HeadlessFactory = Box<dyn FnOnce() -> (Controller, Geometry) + Send>;

enum AppSourceInit {
    Production(Mutex<Option<Box<PreGui>>>),
    Headless {
        factory: Mutex<Option<HeadlessFactory>>,
        handle: Option<HeadlessHandle>,
    },
}

#[derive(Clone, Default)]
pub struct AppProps {
    init: Option<Arc<AppSourceInit>>,
}

impl PartialEq for AppProps {
    fn eq(&self, other: &Self) -> bool {
        match (&self.init, &other.init) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Props for AppProps {
    fn spec(_: &mut TsTypes) -> Vec<PropSpec> {
        Vec::new()
    }

    fn initial() -> Self {
        Self::default()
    }

    fn set(&mut self, _: &str, _: Option<AnyValue>) -> Result<bool, PropError> {
        Ok(false)
    }

    fn set_slot(&mut self, _: &str, _: Option<Slot>) -> bool {
        false
    }

    fn set_children(&mut self, _: Children) -> bool {
        false
    }
}

pub(crate) fn production_root(pre: PreGui) -> Root {
    let init = Arc::new(AppSourceInit::Production(Mutex::new(Some(Box::new(pre)))));
    Root::new::<App>(move || AppProps {
        init: Some(init.clone()),
    })
    .app_id("TapRelay")
    .tokens(taprelay_ui::theme_tokens())
}

pub fn headless_root(controller: Controller, geometry: Geometry) -> Root {
    let payload = Mutex::new(Some(SendHeadless::new(controller, geometry)));
    headless_root_with(move || {
        let taken = payload
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .expect("headless_root factory runs once");
        (taken.controller, taken.geometry)
    })
}

pub fn headless_root_with(make: impl FnOnce() -> (Controller, Geometry) + Send + 'static) -> Root {
    build_headless_root(make, None)
}

pub fn headless_app(controller: Controller, geometry: Geometry) -> (Root, HeadlessHandle) {
    let payload = Mutex::new(Some(SendHeadless::new(controller, geometry)));
    headless_app_with(move || {
        let taken = payload
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .expect("headless_app factory runs once");
        (taken.controller, taken.geometry)
    })
}

pub fn headless_app_with(
    make: impl FnOnce() -> (Controller, Geometry) + Send + 'static,
) -> (Root, HeadlessHandle) {
    let handle = HeadlessHandle::new();
    let root = build_headless_root(make, Some(handle.clone()));
    (root, handle)
}

fn build_headless_root(
    make: impl FnOnce() -> (Controller, Geometry) + Send + 'static,
    handle: Option<HeadlessHandle>,
) -> Root {
    let init = Arc::new(AppSourceInit::Headless {
        factory: Mutex::new(Some(Box::new(make))),
        handle,
    });
    Root::new::<App>(move || AppProps {
        init: Some(init.clone()),
    })
    .app_id("TapRelay")
    .tokens(taprelay_ui::theme_tokens())
}

pub struct App;

impl Component for App {
    type Props = AppProps;
    type Event = NoEvent;

    fn view(props: Self::Props, _cx: Scope<NoEvent>) -> impl IntoElement {
        taprelay_ui::install_theme();
        set_quit_mode(QuitMode::Explicit);

        let Some(init) = props.init else {
            return view().into_element();
        };

        let (controller, geometry, is_headless, handle) = match &*init {
            AppSourceInit::Production(slot) => {
                let Some(pre) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                    return view().into_element();
                };
                let pre = *pre;
                let geometry = pre.config.window.clone();
                let tray_labels = pre.tray_labels();
                let dispatcher: MainThreadDispatcher = Arc::new(|job| {
                    drop(run_on_main_thread(job));
                });
                let proxy = DesktopProxy::new(dispatcher, tray_labels);
                match pre.into_controller(Shell::Proxy(proxy)) {
                    Ok(controller) => (controller, geometry, false, None),
                    Err(error) => {
                        desktop::show_error(&format!("{error:#}"));
                        quit();
                        return view().into_element();
                    }
                }
            }
            AppSourceInit::Headless { factory, handle } => {
                let Some(make) = factory.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                    return view().into_element();
                };
                let (controller, geometry) = make();
                (controller, geometry, true, handle.clone())
            }
        };

        let ctx = UiContext::new(controller, geometry.clone());
        provide_context(ctx.clone());

        #[cfg(target_os = "macos")]
        {
            let ui = ctx.ui;
            let locale = computed(move || ui.with(|u| u.locale.clone()));
            let ctx_menu = ctx.clone();
            effect(move || {
                let current_locale = locale.get();
                untracked(|| super::bootstrap::update_macos_menu(&ctx_menu, &current_locale));
            });
        }

        if let Some(handle) = handle {
            let close_inner = handle.inner.clone();
            cleanup(move || {
                let mut inner = close_inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.closed = true;
                inner.queue.clear();
                if let Some(waker) = inner.waker.take() {
                    waker.wake();
                }
            });
            spawn(HandlePump {
                inner: handle.inner,
                ctx: ctx.clone(),
            });
        }

        on_reopen({
            let ctx = ctx.clone();
            move || ctx.dispatch(UiCommand::App(Action::Show, String::new()))
        });

        on_quit_request({
            let ctx = ctx.clone();
            move || super::window::shutdown_and_quit(&ctx)
        });

        on_app_quit({
            let ctx = ctx.clone();
            move || {
                ctx.shutdown_fast();
                async {}
            }
        });

        set_interval(Duration::from_millis(50), {
            let ctx = ctx.clone();
            move || {
                if ctx.auto_pump() {
                    ctx.pump_tick(!is_headless);
                }
            }
        });

        super::window::render_main_window(&ctx, &geometry)
    }
}
