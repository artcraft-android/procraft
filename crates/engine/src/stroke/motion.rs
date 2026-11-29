use super::PathPoint;
use std::f64::consts::{PI, TAU};

pub(super) const TIP_MS: f64 = 25.0;
const MAX_FFT: usize = 1024;
const MOTION_FRINGE: f64 = 0.001;
const FFT_BLOCK_MIN: usize = 64;
const PREVIEW_PIXEL: f64 = 1.0 / 1024.0;

pub(super) type Control = [f64; 3];

#[derive(Debug, PartialEq)]
pub(super) struct MotionFilter {
    weights: Vec<f64>,
    convolution: Vec<[f64; 2]>,
    radius: usize,
    gains: Control,
}

impl MotionFilter {
    pub fn new(stabilization: f32, motion: f32, expression: f32, rate: f64, gains: [f32; 2]) -> Self {
        let radius = (120.0 * f64::from(stabilization.clamp(0.0, 1.0)).powf(2.2)) as usize;
        let weights = if motion > 0.0 { motion_weights(motion, expression, rate) } else { Vec::new() };
        let mut convolution = Vec::new();
        if weights.len() > 128 {
            let size = (weights.len() - 1 + FFT_BLOCK_MIN).next_power_of_two();
            convolution.resize(size, [0.0; 2]);
            for (bin, weight) in convolution.iter_mut().zip(weights.iter().rev()) {
                bin[0] = *weight;
            }
            fft(&mut convolution, false);
        }
        let gains = [gains[0], gains[0], gains[1]].map(f64::from);
        Self { weights, convolution, radius, gains }
    }

    pub fn reach(&self) -> usize {
        self.weights.len() / 2 + self.radius
    }

    pub fn holds_endpoint(&self, detached: bool) -> bool {
        !detached && self.gains[0] == 1.0
    }

    pub fn advance(&self, points: &[PathPoint], ready: &mut Vec<Control>, detached: bool) {
        self.extend(points, ready, 0, points.len().saturating_sub(self.weights.len() / 2), detached, false);
    }

    fn extend(
        &self,
        points: &[PathPoint],
        ready: &mut Vec<Control>,
        start: usize,
        to: usize,
        detached: bool,
        preview: bool,
    ) {
        let from = start + ready.len();
        if from >= to {
            return;
        }
        let half = self.weights.len() / 2;
        if half == 0 {
            for p in points.iter().take(to).skip(from) {
                self.follow(ready, control(p));
            }
            return;
        }

        let padded: Vec<_> = (from as isize - half as isize..(to + half) as isize)
            .map(|i| mirrored(points, i, detached, control))
            .collect();
        let window = (self.weights.len() - 1).next_power_of_two();
        let stride = (window / 16).max(1);
        let folds = preview && half + stride >= window / 2;
        let mut follow = |offset: usize, mut value: Control| {
            if folds {
                let at = from + offset;
                let rem = offset % stride;
                let lo = at - rem;
                let [ax, ay, ap] = self.window_fold(points, at, lo, window, detached);
                let [bx, by, bp] = self.window_fold(points, at, lo + stride, window, detached);
                let t = rem as f64 / stride as f64;
                let shift = [ax + (bx - ax) * t, ay + (by - ay) * t, ap + (bp - ap) * t];
                // A preview estimate is useful only while it meets the same path at lift.
                if shift[0].hypot(shift[1]) <= PREVIEW_PIXEL && shift[2].abs() <= PREVIEW_PIXEL {
                    for (v, d) in value.iter_mut().zip(shift) {
                        *v += d;
                    }
                }
            }
            self.follow(ready, value);
        };
        if to - from >= FFT_BLOCK_MIN && !self.convolution.is_empty() {
            // Each block overlaps its predecessor by the width of the filter minus one.
            let overlap = self.weights.len() - 1;
            let block_size = self.convolution.len() - overlap;
            let mut scratch = vec![[0.0; 2]; self.convolution.len()];
            let mut values = vec![[0.0; 3]; block_size.min(to - from)];
            let scale = 1.0 / self.convolution.len() as f64;
            for start in (0..to - from).step_by(block_size) {
                let count = block_size.min(to - from - start);
                let input = padded.iter().skip(start).take(count + overlap);
                // The real filter can run both position channels in one complex FFT.
                let xy = input.clone().map(|&[x, y, _]| [x, y]).chain(std::iter::repeat([0.0; 2]));
                for (bin, p) in scratch.iter_mut().zip(xy) {
                    *bin = p;
                }
                self.convolve(&mut scratch);
                let xy = scratch.iter().skip(overlap).take(count);
                for (value, &[x, y]) in values.iter_mut().zip(xy) {
                    *value = [x * scale, y * scale, 0.0];
                }
                let pressure = input.map(|&[_, _, p]| [p, 0.0]).chain(std::iter::repeat([0.0; 2]));
                for (bin, p) in scratch.iter_mut().zip(pressure) {
                    *bin = p;
                }
                self.convolve(&mut scratch);
                let pressure = scratch.iter().skip(overlap).take(count);
                for (i, (&[x, y, _], &[pressure, _])) in values.iter().zip(pressure).enumerate() {
                    follow(start + i, [x, y, pressure * scale]);
                }
            }
            return;
        }
        for (i, window) in padded.windows(self.weights.len()).enumerate() {
            let mut value = [0.0; 3];
            for (&w, &p) in self.weights.iter().zip(window) {
                for (v, p) in value.iter_mut().zip(p) {
                    *v += w * p;
                }
            }
            follow(i, value);
        }
    }

    // Samples inside both windows already have their exact convolution above.
    fn window_fold(&self, points: &[PathPoint], at: usize, centre: usize, width: usize, detached: bool) -> Control {
        let width = width as isize;
        let first = centre as isize - width / 2;
        let last = first + width;
        let tap = at as isize - (self.weights.len() / 2) as isize;
        let start = (first - tap).clamp(0, self.weights.len() as isize) as usize;
        let end = (last - tap).clamp(0, self.weights.len() as isize) as usize;
        let mut shift = [0.0; 3];
        let weights = self.weights.iter().enumerate();
        for (i, &weight) in weights.clone().take(start).chain(weights.skip(end)) {
            let pos = tap + i as isize;
            let wrap = first + (pos - first).rem_euclid(width);
            let a = mirrored(points, pos, detached, control);
            let b = mirrored(points, wrap, detached, control);
            for (d, (a, b)) in shift.iter_mut().zip(a.into_iter().zip(b)) {
                *d += (b - a) * weight;
            }
        }
        shift
    }

    fn convolve(&self, block: &mut [[f64; 2]]) {
        fft(block, false);
        for ([re, im], &[kr, ki]) in block.iter_mut().zip(&self.convolution) {
            (*re, *im) = (*re * kr - *im * ki, *re * ki + *im * kr);
        }
        fft(block, true);
    }

    fn follow(&self, ready: &mut Vec<Control>, mut value: Control) {
        if let Some(last) = ready.last() {
            for (v, (last, gain)) in value.iter_mut().zip(last.iter().copied().zip(self.gains)) {
                *v = last + (*v - last) * gain;
            }
        }
        ready.push(value);
    }

    pub fn settled(&self, ready: &[Control], from: usize, to: usize) -> Vec<[f32; 3]> {
        if from >= to {
            return Vec::new();
        }
        let position = |i| mirrored(ready, i, false, |v| *v);
        let radius = self.radius as isize;
        let first = from as isize;
        let mut sum = [0.0; 3];
        for i in first - radius..=first + radius {
            let p = position(i);
            for (total, p) in sum.iter_mut().zip(p) {
                *total += p;
            }
        }
        let n = (2 * self.radius + 1) as f64;
        (first..to as isize)
            .map(|i| {
                let value = sum.map(|v| (v / n) as f32);
                let (minus, plus) = (position(i - radius), position(i + radius + 1));
                for (total, (plus, minus)) in sum.iter_mut().zip(plus.into_iter().zip(minus)) {
                    *total += plus - minus;
                }
                value
            })
            .collect()
    }

    pub fn tip(&self, points: &[PathPoint], ready: &[Control], from: usize, detached: bool) -> Vec<[f32; 3]> {
        self.tail(points, ready, from, detached, false)
    }

    pub fn preview(&self, points: &[PathPoint], ready: &[Control], from: usize, detached: bool) -> Vec<[f32; 3]> {
        self.tail(points, ready, from, detached, true)
    }

    fn tail(
        &self,
        points: &[PathPoint],
        ready: &[Control],
        from: usize,
        detached: bool,
        preview: bool,
    ) -> Vec<[f32; 3]> {
        if from == points.len() {
            return Vec::new();
        }
        let start = from.saturating_sub(self.radius).min(ready.len().saturating_sub(1));
        let mut live = ready.get(start..).unwrap_or_default().to_vec();
        self.extend(points, &mut live, start, points.len(), detached, preview);
        self.settled(&live, from - start, points.len() - start)
    }
}

fn control(p: &PathPoint) -> Control {
    [f64::from(p.pos.x), f64::from(p.pos.y), f64::from(p.pressure)]
}

fn mirrored<T>(points: &[T], i: isize, detached: bool, control: impl Fn(&T) -> Control) -> Control {
    let len = points.len();
    if let Some(p) = points.get(i as usize) {
        return control(p);
    }
    let [first, .., end] = points else {
        return points.first().map(control).unwrap_or_default();
    };
    let last = len - 1;
    if detached {
        let n = i.rem_euclid((2 * last) as isize) as usize;
        return control(points.get(n.min(2 * last - n)).unwrap_or(first));
    }
    let n = i.unsigned_abs();
    let (turn, at) = (n / last, n % last);
    let middle = control(points.get(if turn.is_multiple_of(2) { at } else { last - at }).unwrap_or(first));
    let [ax, ay, ap] = control(first);
    let [bx, by, bp] = middle;
    let [cx, cy, cp] = control(end);
    let reflect = |first, middle, end| {
        let slope = end - first;
        match (i < 0, turn.is_multiple_of(2)) {
            (true, true) => 2.0 * first - middle - turn as f64 * slope,
            (true, false) => middle - (turn + 1) as f64 * slope,
            (false, true) => middle + turn as f64 * slope,
            (false, false) => 2.0 * end - middle + (turn - 1) as f64 * slope,
        }
    };
    [reflect(ax, bx, cx), reflect(ay, by, cy), reflect(ap, bp, cp)]
}

fn motion_weights(amount: f32, expression: f32, rate: f64) -> Vec<f64> {
    let strength = f64::from(amount.clamp(0.0, 1.0)).powf(f64::from(0.01_f32));
    let cutoff = rate * (1.0 - strength) + strength / 16.0;
    let requested = rate / cutoff * (1.0 + 7.0 * f64::from(expression.clamp(0.0, 1.0)));
    let size = (requested.ceil() as usize).next_power_of_two().clamp(2, MAX_FFT);
    let span = requested.min((size - 1) as f64);
    let band = 2.0 * cutoff / rate;
    let mut spectrum = vec![[0.0; 2]; size];
    for (i, bin) in spectrum.iter_mut().take(span.ceil() as usize).enumerate() {
        let x = (i as f64 + 1.0 - span / 2.0) * band * PI;
        let sinc = if x == 0.0 { 1.0 } else { x.sin() / x };
        let t = TAU * i as f64 / span;
        let window = 0.35874999 - 0.48829001 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos();
        bin[0] = band * sinc * window;
    }
    fft(&mut spectrum, false);
    let half = size / 2;
    let (positive, negative) = spectrum.split_at_mut(half + 1);
    for bin in positive.iter_mut() {
        *bin = [bin[0].hypot(bin[1]), 0.0];
    }
    for (dst, src) in negative.iter_mut().zip(positive.iter().take(half).skip(1).rev()) {
        *dst = *src;
    }
    let peak = spectrum.iter().map(|bin| bin[0]).fold(0.0, f64::max);
    if peak == 0.0 {
        return Vec::new();
    }
    fft(&mut spectrum, true);

    // At the edges of a Fourier window some input is folded back into it.
    // Fold those contributions into the weights before applying them.
    let mut weights = vec![0.0; size + 1];
    let bins = spectrum.iter().skip(half).chain(spectrum.iter().take(half));
    for (i, &[bin, _]) in bins.enumerate() {
        let edge = i.abs_diff(i.clamp(size / 4, 3 * size / 4));
        let blend = (1.0 - (TAU * edge as f64 / size as f64).cos()) * 0.5;
        let gain = bin / (size as f64 * peak);
        if let Some(w) = weights.get_mut(i) {
            *w += gain * (1.0 - blend);
        }
        if let Some(w) = weights.get_mut(size - i) {
            *w += gain * blend;
        }
    }
    // Drop only the fringe of the kernel, before it is ever used on the path.
    let mut fringe = 0.0;
    let trim = weights
        .iter()
        .zip(weights.iter().rev())
        .take(half)
        .take_while(|(a, b)| {
            fringe += a.abs() + b.abs();
            fringe <= MOTION_FRINGE
        })
        .count();
    weights.truncate(weights.len() - trim);
    weights.drain(..trim);
    let centre = weights.len() / 2;
    let correction = 1.0 - weights.iter().sum::<f64>();
    if let Some(w) = weights.get_mut(centre) {
        *w += correction;
    }
    weights
}

fn fft(data: &mut [[f64; 2]], inverse: bool) {
    let size = data.len();
    let mut reversed = 0;
    for i in 1..size {
        let mut bit = size / 2;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit /= 2;
        }
        reversed ^= bit;
        if i < reversed {
            data.swap(i, reversed);
        }
    }
    let mut width = 2;
    while width <= size {
        let direction = if inverse { 1.0 } else { -1.0 };
        let (sine, cosine) = (direction * TAU / width as f64).sin_cos();
        for chunk in data.chunks_exact_mut(width) {
            let (left, right) = chunk.split_at_mut(width / 2);
            let (mut wr, mut wi) = (1.0, 0.0);
            for (a, b) in left.iter_mut().zip(right) {
                let re = b[0] * wr - b[1] * wi;
                let im = b[0] * wi + b[1] * wr;
                *b = [a[0] - re, a[1] - im];
                *a = [a[0] + re, a[1] + im];
                (wr, wi) = (wr * cosine - wi * sine, wr * sine + wi * cosine);
            }
        }
        width *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Vec2;

    #[test]
    fn live_windows_meet_the_settled_path_at_lift() {
        let mut weights = vec![0.0; 17];
        weights[0] = 0.0001;
        weights[8] = 0.9998;
        weights[16] = 0.0001;
        let filter = MotionFilter { weights, convolution: Vec::new(), radius: 4, gains: [0.7; 3] };
        let points: Vec<_> = (0..73)
            .map(|i| PathPoint {
                pos: Vec2::new(i as f32 * 0.1, (i as f32 * 0.13).sin()),
                pressure: 0.5,
                soft: [1.0; 5],
                tilt: 0.0,
                azimuth: 0.0,
                roll: 0.0,
                speed: 0.0,
                ms: i as f64,
            })
            .collect();
        for detached in [false, true] {
            let mut ready = Vec::new();
            filter.advance(&points, &mut ready, detached);
            let from = points.len() - 10;
            let live = filter.preview(&points, &ready, from, detached);
            let whole = filter.tip(&points, &ready, 0, detached);
            let end = filter.tip(&points, &ready, from, detached);
            assert_eq!(end, whole[from..]);
            assert_ne!(live, end);
            for (&[x, y, p], [a, b, q]) in live.iter().zip(end) {
                assert!(f64::from((x - a).hypot(y - b)) <= PREVIEW_PIXEL);
                assert!(f64::from((p - q).abs()) <= PREVIEW_PIXEL);
            }
        }
    }
}
