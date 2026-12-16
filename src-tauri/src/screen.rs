use pebble_core::observe::{drop_repeats, listing};
use pebble_core::trace::Run;
use pebble_platform::macos::{MacElements, MacInput, MacScreen};
use pebble_platform::{AppRef, Element, Elements, Input, Screen};

/// What the model is shown for one step.
pub struct Seen {
    pub jpeg: Vec<u8>,
    /// The saved frame's file name, or a note that it was skipped.
    pub frame: String,
    pub elements: Vec<Element>,
    pub listing: String,
    pub app: String,
    pub screen: (f64, f64),
}

/// Takes the screenshot and the element list, and saves the frame to the run.
pub fn look(run: &mut Run, app: Option<&AppRef>) -> Result<Seen, String> {
    let shot = MacScreen.capture()?;
    let saved = run
        .save_frame(|q| shot.jpeg(q))
        .map_err(|e| e.to_string())?;
    let jpeg = match &saved {
        Some(name) => std::fs::read(run.dir().join(name)).map_err(|e| e.to_string())?,
        None => shot.jpeg(50),
    };
    let mut elements = app.map(|a| MacElements.list(a.pid)).unwrap_or_default();
    drop_repeats(&mut elements);
    let name = app.map(|a| a.name.as_str()).unwrap_or("unknown");
    let screen = MacInput.screen_size();
    let listing = listing(name, &mut elements, screen);
    let frame = saved.unwrap_or_else(|| "frame skipped: run size limit".into());
    Ok(Seen {
        jpeg,
        frame,
        elements,
        listing,
        app: name.to_string(),
        screen,
    })
}
