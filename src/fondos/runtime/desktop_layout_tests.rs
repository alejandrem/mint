use super::*;

#[test]
fn raised_desktop_places_the_video_after_the_icon_host() {
    let choice = choose_parent(DesktopCandidates {
        raised: true,
        shell: 10,
        shell_parent: 20,
        sibling_worker: 30,
        ..Default::default()
    });
    assert_eq!(
        choice,
        Some(DesktopParentChoice {
            parent: 20,
            behind: 10
        })
    );
}

#[test]
fn classic_desktop_prefers_the_sibling_wallpaper_worker() {
    let choice = choose_parent(DesktopCandidates {
        shell: 10,
        shell_parent: 20,
        sibling_worker: 30,
        nested_worker: 40,
        ..Default::default()
    });
    assert_eq!(
        choice,
        Some(DesktopParentChoice {
            parent: 30,
            behind: 0
        })
    );
}

#[test]
fn nested_worker_is_used_when_the_sibling_worker_is_missing() {
    let choice = choose_parent(DesktopCandidates {
        nested_worker: 40,
        ..Default::default()
    });
    assert_eq!(
        choice,
        Some(DesktopParentChoice {
            parent: 40,
            behind: 0
        })
    );
}

#[test]
fn shell_layer_fallback_stays_behind_icons() {
    let choice = choose_parent(DesktopCandidates {
        shell: 10,
        shell_parent: 20,
        ..Default::default()
    });
    assert_eq!(
        choice,
        Some(DesktopParentChoice {
            parent: 20,
            behind: 10
        })
    );
}

#[test]
fn missing_shell_and_worker_layers_are_rejected() {
    assert_eq!(choose_parent(DesktopCandidates::default()), None);
}
