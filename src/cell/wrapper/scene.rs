//! The machine in space, drawn with the blocks and tubes of the palletizer.

use super::machine::Line;
use super::*;
use crate::gui::{BLUE, DARK, GREY, IO_HIGH, ORANGE, rgb};

/// Low corner and width of the enclosure of the I/O module.
const IO_BOX: (Point, f64) = ([-900.0, -350.0, 300.0], 240.0);
const CABINET: [f64; 2] = [500.0, 300.0];

pub fn draw(m: &Line, c: &mut Scene, s: &Shown, [size, top]: [f64; 2]) {
    c.grid(s.dark, 500.0);
    c.shadows(&[([-1000.0, 120.0], [-150.0, 150.0]), ([CABINET[0], CABINET[0] + 600.0], [CABINET[1], CABINET[1] + 400.0])], s.dark, 45.0);
    let (path, y) = ([[-1000.0, top], [120.0, top]], [-120.0, 120.0]);
    c.belt(&path, y, m.travel);
    c.rails(&path, y, 80.0);
    for x in [-800.0, 0.0] {
        c.legs(x, [-145.0, 145.0], top - 80.0);
    }
    let h = size / 2.0;
    let boxed = |c: &mut Scene, x: f64, y: f64| c.block([x - h + 2.0, x + h - 2.0], [y - h, y + h], [top, top + 150.0], rgb(0xC99A5B));
    m.boxes.iter().for_each(|x| boxed(c, *x, 0.0));
    m.pushed.iter().for_each(|t| boxed(c, 0.0, -300.0 - 200.0 * t));
    c.block([110.0, 125.0], y, [top, top + 90.0], ORANGE);
    let y = 130.0 - s.axes[0];
    c.block([-90.0, 90.0], [y, y + 20.0], [top + 20.0, top + 130.0], BLUE);
    c.tube([0.0, y + 20.0, top + 75.0], [0.0, y + 520.0, top + 75.0], 18.0, GREY);
    c.block([-60.0, 60.0], [160.0, 420.0], [top + 20.0, top + 50.0], DARK);
    c.control_cabinet(CABINET, s.lamps());
    c.io_module(IO_BOX.0, IO_BOX.1, s.modules[0]);
}

pub fn names(s: &Shown) -> Vec<(Point, &'static str)> {
    let ([x, y, z], w) = IO_BOX;
    vec![
        ([-500.0, -120.0, 700.0], "Băng tải"),
        ([0.0, 130.0 - s.axes[0], 780.0], "Tay đẩy"),
        ([x + w / 2.0, y, z + IO_HIGH / 2.0], "IO_Bang"),
        ([CABINET[0] + 300.0, CABINET[1], 1700.0], "Tủ điều khiển"),
    ]
}
