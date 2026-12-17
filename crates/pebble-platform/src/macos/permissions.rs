use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_app_kit::NSWorkspace;
use objc2_application_services::AXIsProcessTrusted;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_graphics::{
    CGPreflightListenEventAccess, CGPreflightScreenCaptureAccess, CGRequestListenEventAccess,
    CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSString, NSURL};

use crate::{Permission, Permissions};

pub struct MacPermissions;

fn mic_status() -> AVAuthorizationStatus {
    let audio = unsafe { AVMediaTypeAudio }.expect("audio media type");
    unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) }
}

fn open_settings(p: Permission) {
    let pane = match p {
        Permission::InputMonitoring => "Privacy_ListenEvent",
        Permission::Accessibility => "Privacy_Accessibility",
        Permission::ScreenRecording => "Privacy_ScreenCapture",
        Permission::Microphone => "Privacy_Microphone",
    };
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{pane}");
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&url)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Opens the pane a moment later: macOS adds Pebble to the list just after the request,
/// and a pane that is already loading would miss it. Same approach as nyx-app.
fn open_settings_soon(p: Permission) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        open_settings(p);
    });
}

impl Permissions for MacPermissions {
    fn granted(&self, p: Permission) -> bool {
        match p {
            Permission::InputMonitoring => CGPreflightListenEventAccess(),
            Permission::Accessibility => unsafe { AXIsProcessTrusted() },
            Permission::ScreenRecording => CGPreflightScreenCaptureAccess(),
            Permission::Microphone => mic_status() == AVAuthorizationStatus::Authorized,
        }
    }

    fn grant(&self, p: Permission) {
        match p {
            // The Accessibility check at startup already lists Pebble there.
            Permission::Accessibility => open_settings(p),
            Permission::InputMonitoring => {
                CGRequestListenEventAccess();
                open_settings_soon(p);
            }
            Permission::ScreenRecording => {
                CGRequestScreenCaptureAccess();
                open_settings_soon(p);
            }
            // The microphone pane has no + button: only the system prompt can list Pebble.
            Permission::Microphone if mic_status() == AVAuthorizationStatus::NotDetermined => {
                let audio = unsafe { AVMediaTypeAudio }.expect("audio media type");
                let done = RcBlock::new(|_granted: Bool| {});
                unsafe {
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done)
                };
            }
            Permission::Microphone => open_settings(p),
        }
    }
}
