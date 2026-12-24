//! What happens on the Mac that the control must know of: another app, Space
//! or display, the lock and sleep. Set up once, for as long as the app runs.

use super::control::Input;
use super::{Float, Msg};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSWorkspace,
    NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceDidActivateApplicationNotification,
    NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSNotificationName,
    NSString,
};
use std::ptr::NonNull;

pub fn watch(float: &Float) {
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: constants of AppKit.
    let (moved, screens, ends) = unsafe {
        (
            [
                NSWorkspaceDidActivateApplicationNotification,
                NSWorkspaceActiveSpaceDidChangeNotification,
            ],
            NSApplicationDidChangeScreenParametersNotification,
            [
                NSWorkspaceWillSleepNotification,
                NSWorkspaceSessionDidResignActiveNotification,
            ],
        )
    };
    let moves = || Msg::Moved;
    let locks = || Msg::Control(Input::Locked);
    for name in moved {
        observe(&workspace, name, float, moves);
    }
    observe(
        &NSNotificationCenter::defaultCenter(),
        screens,
        float,
        moves,
    );
    for name in ends {
        observe(&workspace, name, float, locks);
    }
    let everywhere = NSDistributedNotificationCenter::defaultCenter();
    let locked = NSString::from_str("com.apple.screenIsLocked");
    observe(&everywhere, &locked, float, locks);
}

fn observe(
    center: &NSNotificationCenter,
    name: &NSNotificationName,
    float: &Float,
    msg: fn() -> Msg,
) {
    let float = float.clone();
    let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| float.send(msg()));
    // SAFETY: the block may run on any thread, since `Float` only sends.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
    };
    // Never removed.
    std::mem::forget(observer);
}
