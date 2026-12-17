use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

use objc2_foundation::{NSBundle, NSString, NSURL};

use crate::{AppRef, FrontApp};

pub struct MacFrontApp;

impl FrontApp for MacFrontApp {
    fn front(&self) -> Option<AppRef> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let name = app
            .localizedName()
            .map(|n| n.to_string())
            .unwrap_or_default();
        Some(AppRef {
            pid: app.processIdentifier(),
            name,
        })
    }

    fn activate(&self, app: &AppRef) -> bool {
        NSRunningApplication::runningApplicationWithProcessIdentifier(app.pid)
            .is_some_and(|a| a.activateWithOptions(NSApplicationActivationOptions::empty()))
    }

    fn browser_for(&self, url: &str) -> Option<AppRef> {
        let url = NSURL::URLWithString(&NSString::from_str(url))?;
        let app_url = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url)?;
        let bundle = NSBundle::bundleWithURL(&app_url)?.bundleIdentifier()?;
        let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle);
        let app = running.firstObject()?;
        Some(AppRef {
            pid: app.processIdentifier(),
            name: app
                .localizedName()
                .map(|n| n.to_string())
                .unwrap_or_default(),
        })
    }
}
