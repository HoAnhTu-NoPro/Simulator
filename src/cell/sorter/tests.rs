use super::machine::*;
use super::rig::Rig;
use super::*;

fn line(g: &Rig) -> &Line { 
    let m: &dyn Machine = &*g.s.machine.machine;
    unsafe { &*(m as *const dyn Machine as *const Line) }
}

#[test]
fn look() {
    let mut g = Rig::new(&SPEC);
    g.start();
    let (mut eye, mut off, mut gaps) = (false, 0.0, vec![]);
    let (mut full, mut c) = (0, [0u16; 6]);
    for _ in 0..(300.0 / 0.004) as usize {
        g.run(0.004);
        g.sound();
        let inp = g.s.inputs();
        let m = line(&g);
        if eye != inp.input(In::EyeScan) {
            eye = !eye;
            if eye { gaps.push((m.travel[2] - off) as i32) } else { off = m.travel[2] }
        }
        let now = g.status().counters;
        if now[3] != c[3] {
            println!("{:.1} refused, lamps {:b}, full eyes {:b}, chutes {:?}", g.t, g.s.outputs().0 >> 7 & 127, inp.0 >> 22 & 127, (0..7).map(|k| m.parcels.iter().filter(|p| p.chute == Some(k)).map(|p| chute(k).local(p.at)[0] as i32).collect::<Vec<_>>()).collect::<Vec<_>>());
        }
        c.copy_from_slice(&now);
        if inp.input(In::FullLeft1) { full += 1 }
    }
    println!("{:.0} {:?} {} | landed {:?} wrong {}", g.t, g.crash(), g.where_it_is(), line(&g).landed, line(&g).wrong);
    println!("gaps {gaps:?} full {full}");
}
