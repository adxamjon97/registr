//! What differs between two texts, line by line.
use std::ops::Range;

/// Lines `old` of one text give place to lines `new` of the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Part { pub old: Range<usize>, pub new: Range<usize> }
/// The shortest way from one text to the other, by Myers. Texts that have almost nothing in common are one part.
pub fn changes(a: &[&str], z: &[&str]) -> Vec<Part> {
    const FAR: usize = 3000;
    let top = a.iter().zip(z).take_while(|x| x.0 == x.1).count();
    let low = a[top..].iter().rev().zip(z[top..].iter().rev()).take_while(|x| x.0 == x.1).count();
    let (a, z) = (&a[top..a.len() - low], &z[top..z.len() - low]);
    if a.is_empty() && z.is_empty() { return vec![] }
    let whole = vec![Part { old: top..top + a.len(), new: top..top + z.len() }];
    if a.is_empty() || z.is_empty() { return whole }

    // `far[d + k]`: how far the way with `d` steps goes on the diagonal `k`; ways of all steps are kept to walk back
    let (n, m) = (a.len() as isize, z.len() as isize);
    let mut trace: Vec<Vec<isize>> = vec![];
    let mut v = vec![0isize; 2 * FAR + 3];
    let mid = FAR as isize + 1;
    let mut found = None;
    'all: for d in 0..=FAR.min(a.len() + z.len()) as isize {
        for k in (-d..=d).step_by(2) {
            let at = (mid + k) as usize;
            let mut x = if k == -d || k != d && v[at - 1] < v[at + 1] { v[at + 1] } else { v[at - 1] + 1 };
            while x < n && x - k < m && x - k >= 0 && a[x as usize] == z[(x - k) as usize] { x += 1 }
            v[at] = x;
            if x >= n && x - k >= m { found = Some(d); break 'all }
        }
        trace.push(v[(mid - d) as usize..=(mid + d) as usize].to_vec());
    }
    let Some(steps) = found else { return whole };

    let (mut x, mut y) = (n, m);
    let mut parts: Vec<Part> = vec![];
    for d in (1..=steps).rev() {
        let (was, k) = (&trace[d as usize - 1], x - y);
        let at = |k: isize| if k.abs() < d { was[(k + d - 1) as usize] } else { -1 };
        let down = k == -d || k != d && at(k - 1) < at(k + 1);
        let from = if down { k + 1 } else { k - 1 };
        let (px, py) = (at(from), at(from) - from);
        let step = Part { old: px as usize + top..(px + !down as isize) as usize + top, new: py as usize + top..(py + down as isize) as usize + top };
        match parts.last_mut() {
            Some(p) if p.old.start == step.old.end && p.new.start == step.new.end => (p.old.start, p.new.start) = (step.old.start, step.new.start),
            _ => parts.push(step),
        }
        (x, y) = (px, py);
    }
    parts.reverse();
    parts
}
