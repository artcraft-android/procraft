use super::PathPoint;
use std::f64::consts::{PI, TAU};

pub(super) const TIP_MS: f64 = 25.0;
const MAX_FFT: usize = 1024;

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
            convolution.resize(2 * (weights.len() - 1), [0.0; 2]);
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
        self.extend(points, ready, points.len().saturating_sub(self.weights.len() / 2), detached);
    }

    fn extend(&self, points: &[PathPoint], ready: &mut Vec<Control>, to: usize, detached: bool) {
        let from = ready.len();
        if from >= to {
            return;
        }
        let half = self.weights.len() / 2;
        if half == 0 {
            for p in &points[from..to] {
                self.follow(ready, control(p));
            }
            return;
        }

        // Padding and the filter's impulse response only need to be worked out once
        // for the whole range. Each filtered point then takes one dot product.
        let padded: Vec<_> = (from as isize - half as isize..(to + half) as isize)
            .map(|i| mirrored(points, i, detached, control))
            .collect();
        if to - from >= 64 && !self.convolution.is_empty() && padded.len() <= self.convolution.len() {
            let mut scratch = vec![[0.0; 2]; self.convolution.len()];
            let mut values = vec![[0.0; 3]; to - from];
            let scale = 1.0 / scratch.len() as f64;
            for channel in 0..3 {
                scratch.fill([0.0; 2]);
                for (bin, point) in scratch.iter_mut().zip(&padded) {
                    bin[0] = point[channel];
                }
                fft(&mut scratch, false);
                for ([re, im], &[kr, ki]) in scratch.iter_mut().zip(&self.convolution) {
                    (*re, *im) = (*re * kr - *im * ki, *re * ki + *im * kr);
                }
                fft(&mut scratch, true);
                // Circular wrap only touches the samples before the first full window.
                for (value, bin) in values.iter_mut().zip(&scratch[self.weights.len() - 1..]) {
                    value[channel] = bin[0] * scale;
                }
            }
            for value in values {
                self.follow(ready, value);
            }
            return;
        }
        for window in padded.windows(self.weights.len()) {
            let mut value = [0.0; 3];
            for (&w, p) in self.weights.iter().zip(window) {
                for k in 0..3 {
                    value[k] += w * p[k];
                }
            }
            self.follow(ready, value);
        }
    }

    fn follow(&self, ready: &mut Vec<Control>, mut value: Control) {
        if let Some(last) = ready.last() {
            for k in 0..3 {
                value[k] = last[k] + (value[k] - last[k]) * self.gains[k];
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
            for k in 0..3 {
                sum[k] += p[k];
            }
        }
        let n = (2 * self.radius + 1) as f64;
        (first..to as isize)
            .map(|i| {
                let value = sum.map(|v| (v / n) as f32);
                let (minus, plus) = (position(i - radius), position(i + radius + 1));
                for k in 0..3 {
                    sum[k] += plus[k] - minus[k];
                }
                value
            })
            .collect()
    }

    pub fn tip(&self, points: &[PathPoint], ready: &[Control], from: usize, detached: bool) -> Vec<[f32; 3]> {
        if from == points.len() {
            return Vec::new();
        }
        let mut live = ready.to_vec();
        self.extend(points, &mut live, points.len(), detached);
        self.settled(&live, from, points.len())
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
    if len == 1 {
        return control(&points[0]);
    }
    let last = len - 1;
    if detached {
        let n = i.rem_euclid((2 * last) as isize) as usize;
        return control(&points[n.min(2 * last - n)]);
    }
    let n = i.unsigned_abs();
    let (turn, at) = (n / last, n % last);
    let first = control(&points[0]);
    let end = control(&points[last]);
    let middle = control(&points[if turn.is_multiple_of(2) { at } else { last - at }]);
    std::array::from_fn(|k| {
        let slope = end[k] - first[k];
        match (i < 0, turn.is_multiple_of(2)) {
            (true, true) => 2.0 * first[k] - middle[k] - turn as f64 * slope,
            (true, false) => middle[k] - (turn + 1) as f64 * slope,
            (false, true) => middle[k] + turn as f64 * slope,
            (false, false) => 2.0 * end[k] - middle[k] + (turn - 1) as f64 * slope,
        }
    })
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
    // In the packed real transform DC and Nyquist share the first gain.
    let half = size / 2;
    let first = spectrum[0][0].hypot(spectrum[half][0]);
    spectrum[0] = [first, 0.0];
    spectrum[half] = [first, 0.0];
    for bin in &mut spectrum[1..half] {
        *bin = [bin[0].hypot(bin[1]), 0.0];
    }
    for i in half + 1..size {
        spectrum[i] = spectrum[size - i];
    }
    let peak = spectrum.iter().map(|bin| bin[0]).fold(0.0, f64::max);
    if peak == 0.0 {
        return Vec::new();
    }
    fft(&mut spectrum, true);

    // At the edges of a Fourier window some input is folded back into it.
    // Fold those contributions into the weights before applying them.
    let mut weights = vec![0.0; size + 1];
    for i in 0..size {
        let edge = i.abs_diff(i.clamp(size / 4, 3 * size / 4));
        let blend = (1.0 - (TAU * edge as f64 / size as f64).cos()) * 0.5;
        let gain = spectrum[(i + half) % size][0] / (size as f64 * peak);
        weights[i] += gain * (1.0 - blend);
        weights[size - i] += gain * blend;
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
