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
