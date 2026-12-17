//! Running apps, kept up to date by `NSWorkspace` notifications: macOS tells us about
//! launches and terminations, so nothing has to be polled from the system.

use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, PoisonError};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidLaunchApplicationNotification, NSWorkspaceDidTerminateApplicationNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName, NSObjectProtocol,
};
use soundstarter_core::ports::{PortError, ProcessMonitor};
use soundstarter_core::process::{ProcessInfo, ProgramId};

type Apps = Arc<Mutex<BTreeMap<u32, ProgramId>>>;
type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

/// [`ProcessMonitor`] backed by `NSWorkspace`. Child processes are not listed; the muter
/// finds an app's helpers through their bundle identifier instead.
pub struct WorkspaceMonitor {
    apps: Apps,
    center: Retained<NSNotificationCenter>,
    observers: Vec<Observer>,
}

impl WorkspaceMonitor {
    /// Reads the running apps and subscribes to launch and terminate notifications.
    pub fn new() -> Self {
        let workspace = NSWorkspace::sharedWorkspace();
        let running =
            workspace.runningApplications().iter().filter_map(|app| entry(&app)).collect();
        let apps: Apps = Arc::new(Mutex::new(running));
        let center = workspace.notificationCenter();
        // SAFETY: reading AppKit's constant notification names.
        let (launched, terminated) = unsafe {
            (
                NSWorkspaceDidLaunchApplicationNotification,
                NSWorkspaceDidTerminateApplicationNotification,
            )
        };
        let observers = vec![
            observe(&center, launched, Arc::clone(&apps), true),
            observe(&center, terminated, Arc::clone(&apps), false),
        ];
        Self { apps, center, observers }
    }
}

impl Default for WorkspaceMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WorkspaceMonitor {
    fn drop(&mut self) {
        for observer in &self.observers {
            let observer: &AnyObject = observer.as_ref();
            // SAFETY: `observer` is a token returned by `addObserverForName…` on this center.
            unsafe { self.center.removeObserver(observer) };
        }
    }
}

impl ProcessMonitor for WorkspaceMonitor {
    fn snapshot(&mut self) -> Result<Vec<ProcessInfo>, PortError> {
        let apps = self.apps.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(apps
            .iter()
            .map(|(&pid, program)| ProcessInfo { pid, parent_pid: None, program: program.clone() })
            .collect())
    }
}

/// Process id and program id of an app; bundle identifier, else executable name.
fn entry(app: &NSRunningApplication) -> Option<(u32, ProgramId)> {
    let pid = u32::try_from(app.processIdentifier()).ok()?;
    let name = app
        .bundleIdentifier()
        .or_else(|| app.executableURL().and_then(|url| url.lastPathComponent()))?;
    Some((pid, ProgramId::new(&name.to_string())))
}

fn observe(
    center: &NSNotificationCenter,
    name: &NSNotificationName,
    apps: Apps,
    launched: bool,
) -> Observer {
    let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
        // SAFETY: AppKit passes a valid notification for the duration of the callback.
        let notification = unsafe { notification.as_ref() };
        let Some((pid, program)) = running_application(notification).as_deref().and_then(entry)
        else {
            return;
        };
        let mut apps = apps.lock().unwrap_or_else(PoisonError::into_inner);
        if launched {
            apps.insert(pid, program);
        } else {
            apps.remove(&pid);
        }
    });
    // SAFETY: the center copies the block; the returned token is removed in `Drop`. With no
    // queue the block runs on the posting thread (the main thread) and only touches `apps`.
    unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) }
}

fn running_application(notification: &NSNotification) -> Option<Retained<NSRunningApplication>> {
    let info = notification.userInfo()?;
    // SAFETY: reading AppKit's constant user-info key.
    let key: &AnyObject = unsafe { NSWorkspaceApplicationKey };
    info.objectForKey(key)?.downcast::<NSRunningApplication>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_running_apps_without_parents() {
        let mut monitor = WorkspaceMonitor::new();
        let processes = monitor.snapshot().unwrap();
        assert!(processes.iter().all(|process| process.parent_pid.is_none()));
    }
}
