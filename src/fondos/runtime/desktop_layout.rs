#[derive(Clone, Copy, Debug, Default)]
pub struct DesktopCandidates {
    pub raised: bool,
    pub shell: isize,
    pub shell_parent: isize,
    pub sibling_worker: isize,
    pub nested_worker: isize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopParentChoice {
    pub parent: isize,
    pub behind: isize,
}

pub fn choose_parent(c: DesktopCandidates) -> Option<DesktopParentChoice> {
    if c.raised && c.shell != 0 && c.shell_parent != 0 {
        return Some(DesktopParentChoice {
            parent: c.shell_parent,
            behind: c.shell,
        });
    }
    if c.sibling_worker != 0 {
        return Some(worker(c.sibling_worker));
    }
    if c.nested_worker != 0 {
        return Some(worker(c.nested_worker));
    }
    (c.shell != 0 && c.shell_parent != 0).then_some(DesktopParentChoice {
        parent: c.shell_parent,
        behind: c.shell,
    })
}

fn worker(parent: isize) -> DesktopParentChoice {
    DesktopParentChoice { parent, behind: 0 }
}

#[cfg(test)]
#[path = "desktop_layout_tests.rs"]
mod tests;
