use super::*;

fn tracks(names: &[&str]) -> Vec<Track> {
    names.iter().map(|name| Track((*name).into())).collect()
}

#[test]
fn empty_playlist_has_no_current_next_or_previous() {
    let mut list = Playlist::new(vec![]);
    assert!(list.current().is_none());
    assert!(list.next_track().is_none());
    assert!(list.previous().is_none());
    list.set_random(true);
    assert!(list.order().is_empty());
}

#[test]
fn one_track_stays_at_both_navigation_edges() {
    let only = Track("one.mp3".into());
    let mut list = Playlist::new(vec![only.clone()]);
    assert_eq!(list.current(), Some(&only));
    assert!(list.next_track().is_none());
    assert_eq!(list.previous(), Some(&only));
}

#[test]
fn toggling_random_preserves_current_and_history() {
    let mut list = Playlist::new(tracks(&["a", "b", "c", "d"]));
    list.next_track();
    let current = list.current().unwrap().clone();
    let history = list.order()[..2].to_vec();
    list.set_random(true);
    assert_eq!(list.current(), Some(&current));
    assert_eq!(&list.order()[..2], &history);
    assert_eq!(list.order().len(), 4);
}

#[test]
fn repeated_random_state_does_not_reorder_the_queue() {
    let mut list = Playlist::new(tracks(&["a", "b", "c", "d"]));
    list.set_random(true);
    let order = list.order().to_vec();
    list.set_random(true);
    assert_eq!(list.order(), order);
}

#[test]
fn disabling_random_sorts_only_unplayed_tracks() {
    let all = tracks(&["a", "b", "c", "d"]);
    let mut list = Playlist::new(all.clone());
    list.next_track();
    list.set_random(true);
    list.next_track();
    let current = list.current().unwrap().clone();
    let history = list.order()[..=2].to_vec();
    let expected: Vec<_> = all
        .iter()
        .filter(|track| !history.contains(track))
        .cloned()
        .collect();
    list.set_random(false);
    assert_eq!(list.current(), Some(&current));
    assert_eq!(&list.order()[..3], &history);
    assert_eq!(&list.order()[3..], expected);
}

#[test]
fn without_loop_previous_at_start_stays_and_next_at_end_stops() {
    let mut list = Playlist::new(tracks(&["a", "b", "c", "d"]));
    assert!(!list.is_loop());
    // a -> anterior -> a (se queda en la primera, lista para reiniciarla)
    assert_eq!(list.previous().map(|t| t.0.as_os_str()), Some("a".as_ref()));
    list.next_track();
    list.next_track();
    list.next_track();
    assert_eq!(list.current().map(|t| t.0.as_os_str()), Some("d".as_ref()));
    // d -> siguiente -> nada (no se mueve)
    assert!(list.next_track().is_none());
    assert_eq!(list.current().map(|t| t.0.as_os_str()), Some("d".as_ref()));
}

#[test]
fn with_loop_both_edges_wrap_around() {
    let mut list = Playlist::new(tracks(&["a", "b", "c", "d"]));
    list.set_loop(true);
    assert!(list.is_loop());
    // a -> anterior -> d
    assert_eq!(list.previous().map(|t| t.0.as_os_str()), Some("d".as_ref()));
    // d -> siguiente -> a
    assert_eq!(
        list.next_track().map(|t| t.0.as_os_str()),
        Some("a".as_ref())
    );
    // advance_after_finish también envuelve con bucle activo
    list.next_track();
    list.next_track();
    list.next_track();
    assert_eq!(
        list.advance_after_finish().map(|t| t.0.as_os_str()),
        Some("a".as_ref())
    );
    // Apagar el bucle restaura los bordes duros sin cambiar la pista actual
    list.set_loop(false);
    assert_eq!(list.current().map(|t| t.0.as_os_str()), Some("a".as_ref()));
    assert_eq!(list.previous().map(|t| t.0.as_os_str()), Some("a".as_ref()));
}
