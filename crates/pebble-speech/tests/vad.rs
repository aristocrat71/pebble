use pebble_speech::vad::Segmenter;

const RATE: u32 = 16_000;

fn ms(n: usize) -> usize {
    RATE as usize * n / 1000
}

/// A quiet room with a little noise.
fn room(n_ms: usize) -> Vec<f32> {
    (0..ms(n_ms))
        .map(|i| if i % 2 == 0 { 0.001 } else { -0.001 })
        .collect()
}

/// A steady tone as loud as speech.
fn speech(n_ms: usize) -> Vec<f32> {
    (0..ms(n_ms))
        .map(|i| 0.2 * (i as f32 * 0.07).sin())
        .collect()
}

fn hear(parts: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let mut seg = Segmenter::new(RATE);
    // In small pieces, as the microphone gives them.
    let all: Vec<f32> = parts.concat();
    all.chunks(512).flat_map(|c| seg.push(c)).collect()
}

#[test]
fn a_request_ends_at_a_pause_and_keeps_its_first_sound() {
    let heard = hear(&[room(1000), speech(1000), room(1000)]);
    assert_eq!(heard.len(), 1);
    let len = heard[0].len();
    assert!(
        len >= ms(1000 + 500) && len <= ms(1000 + 300 + 600),
        "{len}"
    );
}

#[test]
fn two_requests_with_a_long_pause_between_are_two() {
    let heard = hear(&[room(500), speech(700), room(800), speech(700), room(800)]);
    assert_eq!(heard.len(), 2);
}

#[test]
fn a_short_pause_inside_a_request_does_not_cut_it() {
    let heard = hear(&[room(500), speech(600), room(300), speech(600), room(800)]);
    assert_eq!(heard.len(), 1);
}

#[test]
fn a_click_or_a_quiet_room_is_not_a_request() {
    assert!(hear(&[room(500), speech(60), room(1000)]).is_empty());
    assert!(hear(&[room(3000)]).is_empty());
}

#[test]
fn a_steady_hum_is_learnt_as_the_room_and_speech_above_it_still_counts() {
    let hum = |n_ms| -> Vec<f32> {
        (0..ms(n_ms))
            .map(|i| 0.02 * (i as f32 * 0.3).sin())
            .collect()
    };
    assert!(hear(&[hum(3000)]).is_empty());
    let heard = hear(&[hum(3000), speech(800), hum(1000)]);
    assert_eq!(heard.len(), 1);
    // A fan that starts later is a request for a moment at most, then the room.
    let heard = hear(&[room(1000), hum(8000), speech(800), hum(1000)]);
    assert!(heard.len() <= 2, "{}", heard.len());
    assert!(heard.last().is_some_and(|h| h.len() < ms(3000)));
}

#[test]
fn a_request_without_a_pause_is_cut_at_the_longest() {
    let heard = hear(&[room(500), speech(20_000)]);
    assert_eq!(heard.len(), 1);
    assert!(heard[0].len() <= ms(15_000));
}

#[test]
fn hearing_is_true_only_during_a_request() {
    let mut seg = Segmenter::new(RATE);
    seg.push(&room(500));
    assert!(!seg.hearing());
    seg.push(&speech(300));
    assert!(seg.hearing());
    seg.push(&room(800));
    assert!(!seg.hearing());
}
