use super::machine::Saw;
use super::*;
pub fn draw(_m: &Saw, c: &mut Scene, s: &Shown) { c.grid(s.dark, 500.0); }
pub fn names(_m: &Saw, _s: &Shown) -> Vec<(Point, &'static str)> { vec![] }
