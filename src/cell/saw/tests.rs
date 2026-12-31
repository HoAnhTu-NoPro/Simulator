use super::rig::Rig;
use super::*;

#[test]
fn ten_boxes() {
    let mut g = Rig::new(&SPEC);
    g.start();
    g.until(60.0, |g| g.status().counters[0] == 10);
    g.press(STOP);
    assert!(!g.status().running);
    g.press(START);
    g.until(60.0, |g| g.status().counters[0] == 12);
}

#[test]
fn late_commands_as_with_a_real_plc() {
    let mut g = Rig::late(&SPEC, &[], 6);
    g.start();
    g.until(60.0, |g| g.status().counters[0] == 5);
}
