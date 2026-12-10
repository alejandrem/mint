use super::*;

#[test]
fn volume_converts_percent_to_gain() {
    assert_eq!(volume_gain(0), Ok(0.0));
    assert_eq!(volume_gain(100), Ok(1.0));
    assert_eq!(volume_gain(200), Ok(2.0));
}

#[test]
fn volume_rejects_values_over_limit() {
    assert!(volume_gain(201).is_err());
}

#[test]
fn playback_state_can_be_paused_and_resumed() {
    let (sink, _queue) = Sink::new();
    set_paused(&sink, true);
    assert!(sink.is_paused());
    set_paused(&sink, false);
    assert!(!sink.is_paused());
}
