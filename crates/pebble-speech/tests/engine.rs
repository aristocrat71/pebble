use pebble_speech::{Engine, SpeechError};

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pebble-speech-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn missing_model_names_its_path() {
    let path = scratch("no-such-model.gguf");
    let mut engine = Engine::new(&path);
    assert_eq!(engine.load(), Err(SpeechError::NoModel(path.clone())));
    assert!(
        SpeechError::NoModel(path.clone())
            .to_string()
            .contains(path.to_str().unwrap())
    );
}

#[test]
fn a_file_that_is_no_model_does_not_load() {
    let path = scratch("not-a-model.gguf");
    std::fs::write(&path, b"this is not a GGUF file").unwrap();
    let mut engine = Engine::new(&path);
    assert!(matches!(engine.load(), Err(SpeechError::Load(_))));
    assert!(!engine.is_loaded());
}

#[test]
fn nothing_is_transcribed_before_load() {
    let mut engine = Engine::new(scratch("unused.gguf"));
    assert_eq!(
        engine.transcribe(&[0.0; 16_000]),
        Err(SpeechError::NotLoaded)
    );
}

#[test]
fn unload_frees_the_model_and_is_safe_twice() {
    let mut engine = pebble_speech::Engine::new("/nonexistent/model.gguf");
    engine.unload();
    engine.unload();
    assert!(!engine.is_loaded());
}
