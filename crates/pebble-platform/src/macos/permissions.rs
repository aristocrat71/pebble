use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_app_kit::NSWorkspace;
use objc2_application_services::{
    AXIsProcessTrusted, AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt,
};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_core_graphics::{
    CGPreflightListenEventAccess, CGPreflightScreenCaptureAccess, CGRequestListenEventAccess,
    CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSString, NSURL};

use crate::{Permission, Permissions};

pub struct MacPermissions;

impl Permissions for MacPermissions {
    fn granted(&self, p: Permission) -> bool {
        match p {
            Permission::InputMonitoring => CGPreflightListenEventAccess(),
            Permission::Accessibility => unsafe { AXIsProcessTrusted() },
            Permission::ScreenRecording => CGPreflightScreenCaptureAccess(),
            Permission::Microphone => {
                let audio = unsafe { AVMediaTypeAudio }.expect("audio media type");
                let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) };
                status == AVAuthorizationStatus::Authorized
            }
        }
    }

    fn request(&self, p: Permission) {
        match p {
            Permission::InputMonitoring => {
                CGRequestListenEventAccess();
            }
            Permission::Accessibility => {
                let prompt = CFDictionary::<CFString, CFBoolean>::from_slices(
                    &[unsafe { kAXTrustedCheckOptionPrompt }],
                    &[CFBoolean::new(true)],
                );
                unsafe { AXIsProcessTrustedWithOptions(Some(prompt.as_opaque())) };
            }
            Permission::ScreenRecording => {
                CGRequestScreenCaptureAccess();
            }
            Permission::Microphone => {
                let audio = unsafe { AVMediaTypeAudio }.expect("audio media type");
                let done = RcBlock::new(|_granted: Bool| {});
                unsafe {
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done)
                };
            }
        }
    }

    fn open_settings(&self, p: Permission) {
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
}
