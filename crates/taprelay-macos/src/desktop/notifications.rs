use block2::{DynBlock, RcBlock};
use objc2::{
    AnyThread, MainThreadMarker, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol},
};
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
    UNNotificationRequest, UNNotificationSettings, UNUserNotificationCenter,
};
use std::{
    cell::{Cell, RefCell},
    ptr::NonNull,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use taprelay_core::ports::NotificationPermission;

const DEFAULT_ACTION: &str = "com.apple.UNNotificationDefaultActionIdentifier";
const STATUS_NOTIFICATION_ID: &str = "taprelay-status";
const PRESENTATION_LIST_AND_BANNER: usize = (1 << 3) | (1 << 4);

thread_local! {
    static DELEGATE: RefCell<Option<Retained<NotificationDelegate>>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "TapRelayNotificationDelegate"]
    struct NotificationDelegate;

    unsafe impl NSObjectProtocol for NotificationDelegate {}

    impl NotificationDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &AnyObject,
            _notification: &AnyObject,
            done: &DynBlock<dyn Fn(usize)>,
        ) {
            done.call((PRESENTATION_LIST_AND_BANNER,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &AnyObject,
            response: &AnyObject,
            done: &DynBlock<dyn Fn()>,
        ) {
            // SAFETY: Documented properties of UNNotificationResponse and UNNotification.
            let (id, action) = unsafe {
                let notification: Retained<AnyObject> = msg_send![response, notification];
                let request: Retained<AnyObject> = msg_send![&*notification, request];
                let id: Retained<NSString> = msg_send![&*request, identifier];
                let action: Retained<NSString> = msg_send![response, actionIdentifier];
                (id.to_string(), action.to_string())
            };
            if id == STATUS_NOTIFICATION_ID && action == DEFAULT_ACTION {
                super::request_show();
            }
            done.call(());
        }
    }
);

pub(super) fn install_delegate() -> std::io::Result<()> {
    let _main_thread = MainThreadMarker::new().ok_or_else(|| {
        std::io::Error::other("Notification delegate requires the application main thread")
    })?;
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return Ok(());
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    // SAFETY: UNUserNotificationCenter's delegate property is weak; DELEGATE retains our instance.
    unsafe {
        let current: Option<Retained<AnyObject>> = msg_send![&*center, delegate];
        if current.is_some() {
            return Ok(());
        }
        let delegate: Retained<NotificationDelegate> =
            msg_send![NotificationDelegate::alloc(), init];
        let (): () = msg_send![&*center, setDelegate: &*delegate];
        DELEGATE.with(|slot| *slot.borrow_mut() = Some(delegate));
    }
    Ok(())
}

#[derive(Default)]
struct Snapshot {
    permission: NotificationPermission,
    in_flight: bool,
}

pub(super) struct Notifications {
    bundled: bool,
    snapshot: Arc<Mutex<Snapshot>>,
    last_refresh: Cell<Option<Instant>>,
}

impl Notifications {
    pub fn new() -> Self {
        Self {
            // UserNotifications aborts the process for an unbundled executable.
            bundled: NSBundle::mainBundle().bundleIdentifier().is_some(),
            snapshot: Arc::default(),
            last_refresh: Cell::new(None),
        }
    }

    pub fn permission(&self) -> NotificationPermission {
        if !self.bundled {
            return NotificationPermission::Unavailable;
        }
        let mut snapshot = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        let permission = snapshot.permission;
        if snapshot.in_flight
            || self
                .last_refresh
                .get()
                .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
        {
            return permission;
        }
        snapshot.in_flight = true;
        drop(snapshot);
        self.last_refresh.set(Some(Instant::now()));
        let state = self.snapshot.clone();
        let callback = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // The framework owns settings for the duration of this callback.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let mut snapshot = state.lock().unwrap_or_else(|e| e.into_inner());
            snapshot.permission = match status {
                UNAuthorizationStatus::NotDetermined => NotificationPermission::NotDetermined,
                UNAuthorizationStatus::Denied => NotificationPermission::Denied,
                UNAuthorizationStatus::Authorized => NotificationPermission::Allowed,
                UNAuthorizationStatus::Provisional => NotificationPermission::Quiet,
                _ => NotificationPermission::Unknown,
            };
            snapshot.in_flight = false;
        });
        // Reading settings does not request authorization or block the UI.
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&callback);
        permission
    }

    pub fn send(&self, title: &str, body: &str) {
        if !self.bundled {
            tracing::warn!("System notifications require an application bundle");
            return;
        }
        let title = title.to_owned();
        let body = body.to_owned();
        let callback = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            if let Some(error) = unsafe { error.as_ref() } {
                tracing::warn!(error = %error.localizedDescription(), "Notification authorization failed");
                return;
            }
            if !granted.as_bool() {
                tracing::info!("System notifications are not authorized");
                return;
            }
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&body));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &NSString::from_str("taprelay-status"),
                &content,
                None,
            );
            let completion = RcBlock::new(|error: *mut NSError| {
                if let Some(error) = unsafe { error.as_ref() } {
                    tracing::warn!(error = %error.localizedDescription(), "System notification rejected");
                } else {
                    // Acceptance is not evidence of a visible banner (Focus,
                    // per-app alert preferences and other OS policies apply).
                    tracing::debug!("System notification accepted by macOS");
                }
            });
            UNUserNotificationCenter::currentNotificationCenter()
                .addNotificationRequest_withCompletionHandler(&request, Some(&completion));
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &callback,
            );
    }
}
