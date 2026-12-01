use super::color::{
  linear_to_oklab, linear_to_srgb, mix_saturated, oklab_to_linear,
  srgb_to_linear,
};
use super::dab::{
  sample_under, Dab, Under, FILTERS, LAID_OVER, MOVES_PAINT, OWN_COLOUR,
  PICKS_BEFORE, PICKS_FROM, TELLS_UNDER,
};
use super::params::Params;
use super::texture::mask_mean_of;

/// A canvas reading one dab asked for, waiting for the app to answer.
struct Asking {
  taps: u8,
  told: Vec<[f32; 4]>,
  /// Linear paint the dab laid. The app reads the layer after the dab lands, so a reading of
  /// this colour at about `own_alpha` is only the dab's own fresh paint on blank canvas.
  laid: [f32; 3],
  own_alpha: f32,
  bend: f32,
  hold: f32,
  mix_p: f32,
}

/// A wet-mix stroke, from its first sample to its last.
pub struct Stroke {
  p: Params,
  /// The foreground colour (sRGB) and opacity the stroke began with.
  colour: [f32; 3],
  opacity: f32,
  /// 0 paint, 1 erase, 2 smudge; 0 finger, 1 pen, 2 mouse.
  tool: u8,
  pointer: u8,
  diameter: f32,
  /// The reservoir: foreground and canvas paint mixed so far, in linear light.
  /// (Host tests read it.)
  pub brush: [f32; 3],
  /// How much paint the last readings found, and whether any reading has arrived.
  canvas_alpha: f32,
  canvas_seen: bool,
  /// Stabilised points (x, y, pressure), the stabiliser, the last raw input, the distance carried
  /// to the next dab, and the number of dabs laid.
  points: Vec<[f32; 3]>,
  stab: [f32; 3],
  last_raw: [f32; 3],
  distance_carry: f32,
  dab_count: u32,
  /// Twice-smoothed hand speed; a finger's or mouse's pressure comes from it.
  vel_ema: f32,
  vel_ema2: f32,
  /// Last sample pressure, so the next cannot jump.
  last_pressure: f32,
  /// Twice-smoothed mixing pressure, so dab colour does not swing with tremor.
  mix_pressure: f32,
  mix_pressure2: f32,
  /// Where the last dab landed, for the two side readings.
  last_dab: [f32; 2],
  /// Mean tip coverage, used to tell the dab's own paint from what was under it.
  mask_mean: f32,
  last_holding: f32,
  /// Readings still outstanding, and dabs laid for the app to answer.
  asking: Vec<Asking>,
  pub out: Vec<Dab>,
}

const POINT_SPACE: f32 = 0.35;
const SPACING: f32 = 0.12;
const TAP_PRESSURE: f32 = 0.45;

/// Catmull-Rom interpolation between `b` and `c`, pulled by `a` and `d`.
fn catmull(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
  let (t2, t3) = (t * t, t * t * t);
  0.5
    * (2.0 * b
      + (-a + c) * t
      + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
      + (-a + 3.0 * b - 3.0 * c + d) * t3)
}

/// Component-wise `a + (b - a) * t`.
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
  std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

impl Stroke {
  pub fn new(
    p: Params,
    colour: [f32; 3],
    opacity: f32,
    diameter: f32,
    tool: u8,
    pointer: u8,
    under: Option<Under>,
  ) -> Self {
    let (mask_mean, last_holding) = (mask_mean_of(p.hardness), p.persistence);
    let mut s = Self {
      p,
      colour,
      opacity: opacity.clamp(0.0, 1.0),
      diameter: diameter.max(1.0),
      tool,
      pointer,
      brush: colour.map(srgb_to_linear),
      canvas_alpha: 0.0,
      canvas_seen: false,
      points: Vec::new(),
      stab: [0.0; 3],
      last_raw: [0.0; 3],
      distance_carry: 0.0,
      dab_count: 0,
      vel_ema: 0.0,
      vel_ema2: 0.0,
      last_pressure: -1.0,
      mix_pressure: 1.0,
      mix_pressure2: 1.0,
      last_dab: [0.0; 2],
      mask_mean,
      last_holding,
      asking: Vec::new(),
      out: Vec::new(),
    };
    // Initial sample: if starting directly over existing paint, pre-blend the reservoir
    // gently (SAI-style pickup on touch down) so the transition begins organically.
    if !s.p.eraser
      && let Some(under) = under
    {
      let radius = (s.diameter * 0.5)
        .min(under.side as f32 * 0.5 - 2.0)
        .max(0.5);
      let cx = under.x0 as f32 + under.side as f32 * 0.5;
      let cy = under.y0 as f32 + under.side as f32 * 0.5;
      if let Some((alpha, canvas_lin)) =
        sample_under(&under, cx, cy, radius, s.p.hardness)
      {
        s.canvas_alpha = alpha;
        s.canvas_seen = true;
        if alpha > 0.05 && s.p.blending > 0.01 {
          let initial_pick = (s.p.blending * alpha * 0.55).clamp(0.0, 0.85);
          s.brush = mix3(s.brush, canvas_lin, initial_pick);
        }
      }
    }
    s
  }

  /// Smooth each sample, walk the spline, and lay dabs along it.
  pub fn add(&mut self, samples: &[[f32; 7]]) {
    let smooth = if self.p.stabilizer <= 0.001 {
      1.0
    } else {
      (1.0 - self.p.stabilizer / 11.2).max(0.08)
    };
    for &[x, y, pressure, _, _, _, ms] in samples {
      let raw = self.sample_pressure(x, y, pressure, ms);
      if self.points.is_empty() {
        let pressed =
          self.pointer == 1 || (pressure.is_finite() && pressure != 1.0);
        self.stab = [
          x,
          y,
          if pressed { raw } else { TAP_PRESSURE }.clamp(0.02, 1.0),
        ];
        self.stamp(x, y, self.stab[2]);
        self.points.push(self.stab);
        continue;
      }
      // The stabiliser leans towards where the hand is.
      self.stab[0] += (x - self.stab[0]) * smooth;
      self.stab[1] += (y - self.stab[1]) * smooth;
      self.stab[2] += (raw - self.stab[2]) * smooth.max(0.25);
      let last = self.points.last().unwrap_or(&self.stab);
      if (self.stab[0] - last[0]).hypot(self.stab[1] - last[1]) < POINT_SPACE {
        continue;
      }
      self.points.push(self.stab);
      let n = self.points.len();
      if n == 2 {
        self.segment([
          self.points[0],
          self.points[0],
          self.points[1],
          self.points[1],
        ]);
      } else if n >= 4 {
        self.segment([
          self.points[n - 4],
          self.points[n - 3],
          self.points[n - 2],
          self.points[n - 1],
        ]);
      }
    }
  }

  /// Pressure from the sample: real for a pen or an explicit pressure, speed-derived otherwise,
  /// then eased so it cannot jump.
  fn sample_pressure(&mut self, x: f32, y: f32, pressure: f32, ms: f32) -> f32 {
    let raw = match self.pointer {
      1 => pressure.clamp(0.0, 1.0),
      _ if pressure != 1.0 && pressure.is_finite() => pressure.clamp(0.0, 1.0),
      _ => {
        let dt = (ms - self.last_raw[2]).max(1.0);
        let velocity = (x - self.last_raw[0]).hypot(y - self.last_raw[1]) / dt;
        self.vel_ema += (velocity - self.vel_ema) * 0.35;
        self.vel_ema2 += (self.vel_ema - self.vel_ema2) * 0.35;
        let vel = (0.92 - self.vel_ema2 * 0.22).clamp(0.32, 0.95);
        vel * (0.45 + 0.55 * ((self.dab_count as f32 + 1.0) / 5.0).min(1.0))
      }
    };
    self.last_raw = [x, y, ms];
    if self.last_pressure < 0.0 {
      self.last_pressure = raw;
    } else {
      self.last_pressure += (raw - self.last_pressure).clamp(-0.06, 0.06);
    }
    self.last_pressure
  }

  /// The spline from `p0` through `p3`, dabbed far enough apart to make a ribbon.
  fn segment(&mut self, [p0, p1, p2, p3]: [[f32; 3]; 4]) {
    let seg_dist = (p2[0] - p1[0]).hypot(p2[1] - p1[1]);
    let steps = (seg_dist * 1.5).ceil().max(4.0) as i32;
    let mut prev = p1;
    for i in 1..=steps {
      let t = i as f32 / steps as f32;
      let p = [
        catmull(p0[0], p1[0], p2[0], p3[0], t),
        catmull(p0[1], p1[1], p2[1], p3[1], t),
        catmull(p0[2], p1[2], p2[2], p3[2], t).clamp(0.02, 1.0),
      ];
      let dist = (p[0] - prev[0]).hypot(p[1] - prev[1]);
      let spacing = (self.radius_at(p[2]) * SPACING).max(0.45);
      let mut walked = 0.0;
      while self.distance_carry + (dist - walked) >= spacing {
        let needed = spacing - self.distance_carry;
        walked += needed;
        let frac = if dist > 0.0001 { walked / dist } else { 0.0 };
        self.stamp(
          prev[0] + (p[0] - prev[0]) * frac,
          prev[1] + (p[1] - prev[1]) * frac,
          prev[2] + (p[2] - prev[2]) * frac,
        );
        self.distance_carry = 0.0;
      }
      self.distance_carry += dist - walked;
      prev = p;
    }
  }

  fn radius_at(&self, pressure: f32) -> f32 {
    let factor =
      self.p.min_size + (1.0 - self.p.min_size) * pressure.powf(0.85);
    (self.diameter * 0.5 * factor).max(0.5)
  }

  /// Update the twice-smoothed mixing pressure and return the pressure-bent parameters:
  /// blending, dilution, persistence, and the pressure they were read at.
  fn pressure_bend(&mut self, pressure: f32) -> (f32, f32, f32, f32) {
    if self.dab_count == 0 {
      self.mix_pressure = pressure;
      self.mix_pressure2 = pressure;
    } else {
      self.mix_pressure += (pressure - self.mix_pressure) * 0.18;
      self.mix_pressure2 += (self.mix_pressure - self.mix_pressure2) * 0.18;
    }
    let mix_p = self.mix_pressure2;
    let p = &self.p;
    (
      p.blending * p.curves[0].eval(mix_p),
      p.dilution * p.curves[1].eval(mix_p),
      p.persistence * p.curves[2].eval(mix_p),
      mix_p,
    )
  }

  /// Fresh ink: softer per-dab deposit so overlapping dabs build smooth intermediate gradients
  /// rather than stamping opaque blocks.
  fn deposit(&self, density: f32, watery: f32, bending: f32) -> f32 {
    let p = &self.p;
    // Scale down per-dab deposit slightly to account for denser spacing (0.12)
    // and give SAI's creamy build-up across mid-tones.
    let spacing_scale = 0.72;
    let mut deposit =
      density * spacing_scale * (1.0 - watery * 0.86) * p.opacity;

    // Over blank canvas, dilution holds the brush back; over paint, blending softens
    // the deposit so underlying hues bleed through progressively.
    let wet_softening = 1.0 - bending * 0.42 * self.canvas_alpha;
    deposit *= ((1.0 - bending) + bending * self.canvas_alpha) * wet_softening;

    if p.blending > 0.4 && self.canvas_alpha > 0.05 {
      deposit = deposit
        .max(density * 0.09 * p.blending * self.canvas_alpha * p.opacity);
    }
    deposit
  }

  /// The reservoir's colour to lay: lightness kept to the foreground as the brush asks, then the
  /// paint-mode chroma boost. Returns linear light (for the reading check) and sRGB (for the dab).
  fn paint_to_lay(&self) -> ([f32; 3], [f32; 3]) {
    let mut linear = self.brush;
    if self.p.lightness > 0.001 {
      let mut lab = linear_to_oklab(linear);
      let own = linear_to_oklab(self.colour.map(srgb_to_linear));
      lab[0] += (own[0] - lab[0]) * self.p.lightness;
      linear = oklab_to_linear(lab).map(|c| c.clamp(0.0, 1.0));
    }
    let mut srgb = linear.map(linear_to_srgb);
    if self.p.paint_mode == 1 {
      let lum = 0.2126 * srgb[0] + 0.7152 * srgb[1] + 0.0722 * srgb[2];
      for c in &mut srgb {
        *c = (*c - lum).mul_add(1.12, lum).clamp(0.0, 1.0);
      }
    }
    (linear, srgb)
  }
  /// Unit vector from the last dab towards (x, y), or zero if there is no usable direction.
  fn back_direction(&self, x: f32, y: f32) -> (f32, f32) {
    if self.points.len() <= 1 {
      return (0.0, 0.0);
    }
    let (px, py) = (x - self.last_dab[0], y - self.last_dab[1]);
    let d = (px * px + py * py).sqrt();
    if d > 0.01 {
      (px / d, py / d)
    } else {
      (0.0, 0.0)
    }
  }
  /// A wet brush's dab: it carries paint from a little behind the stroke and asks for the canvas
  /// on both sides. The deposit still caps what it lays; over blank there is nothing to drag.
  fn set_drag(
    &self,
    dab: &mut Dab,
    x: f32,
    y: f32,
    radius: f32,
    deposit: f32,
    drag: f32,
  ) {
    let floor = if self.canvas_alpha > 0.05 { drag } else { 0.0 };
    dab.flow = deposit.max(floor).clamp(0.0, 1.0);
    dab.flags =
      OWN_COLOUR | MOVES_PAINT | PICKS_FROM | PICKS_BEFORE | LAID_OVER;
    let back = radius * (1.0 + self.p.drag);
    let (dx, dy) = self.back_direction(x, y);
    dab.extra[0] = -dx * back;
    dab.extra[1] = -dy * back;
    dab.paint_share = (1.0 - drag).clamp(0.0, 1.0);
    if self.p.blur > 0.001 {
      dab.flags |= FILTERS;
      dab.extra[2] = self.p.blur;
    }
  }
  /// Ask what lies under the dab: its middle, plus two sides when the brush asks for three taps,
  /// so a stroke crossing a colour edge carries the gradient it finds.
  fn ask_under(
    &mut self,
    x: f32,
    y: f32,
    radius: f32,
    bending: f32,
    holding: f32,
    mix_p: f32,
    laid: [f32; 3],
    flow: f32,
  ) {
    if bending <= 0.001 {
      return;
    }
    let taps = if self.p.taps >= 3 { 3 } else { 1 };
    self.asking.push(Asking {
      taps: taps as u8,
      told: Vec::new(),
      laid,
      own_alpha: (self.mask_mean * flow).clamp(0.0, 0.985),
      bend: bending,
      hold: holding,
      mix_p,
    });
    self.out.push(Dab {
      x,
      y,
      diameter: radius * 2.0,
      flags: TELLS_UNDER,
      kind: 0,
      ..Dab::default()
    });
    if taps == 3 {
      let (dx, dy) = self.back_direction(x, y);
      for side in [-1.0_f32, 1.0] {
        self.out.push(Dab {
          x: x + dx * radius * 0.45 * side,
          y: y + dy * radius * 0.45 * side,
          diameter: radius * 0.9,
          flags: TELLS_UNDER,
          kind: 0,
          ..Dab::default()
        });
      }
    }
  }
  /// Lay one dab: its ink from the reservoir, its bite from the paper's tooth, and its questions
  /// about what lies under it for the next dabs.
  fn stamp(&mut self, x: f32, y: f32, pressure: f32) {
    let (bending, watery, holding, mix_p) = self.pressure_bend(pressure);
    let radius = self.radius_at(pressure);
    let p = &self.p;
    let density = p.min_density + (1.0 - p.min_density) * pressure.powf(0.7);
    let dab_density = (p.density * density).clamp(0.0, 1.0);
    let tip_depth = if p.eraser { 0.5 } else { 0.45 };
    let strength = p.grain * (1.0 - dab_density * tip_depth);
    let mut dab = Dab {
      x,
      y,
      diameter: radius * 2.0,
      opacity: self.opacity,
      ratio: 1.0,
      ..Dab::default()
    };
    if p.eraser || self.tool == 1 {
      dab.flow = dab_density * p.opacity;
      dab.strength = strength;
      self.out.push(dab);
      self.dab_count += 1;
      self.last_dab = [x, y];
      return;
    }
    let deposit = self.deposit(dab_density, watery, bending);
    let (laid_linear, laid_srgb) = self.paint_to_lay();
    dab.flow = deposit.clamp(0.0, 1.0);
    dab.colour = laid_srgb;
    dab.strength = strength;
    self.last_holding = holding;
    if p.drag > 0.001 && self.tool != 1 {
      self.set_drag(
        &mut dab,
        x,
        y,
        radius,
        deposit,
        p.drag * p.curves[0].eval(mix_p),
      );
    } else {
      dab.flags = OWN_COLOUR;
    }
    if p.capped {
      dab.opacity = dab_density;
    }
    let flow = dab.flow;
    self.out.push(dab);
    // Query under-canvas BEFORE updating last_dab so back_direction retains the stroke vector.
    self.ask_under(x, y, radius, bending, holding, mix_p, laid_linear, flow);
    self.last_dab = [x, y];
    self.dab_count += 1;
  }
  /// The answers to one question, weighed to the linear paint and alpha under the whole dab.
  fn read_taps(taps: &[[f32; 4]]) -> (f32, Option<[f32; 3]>) {
    let (mut weight, mut alpha_weight, mut colour) =
      (0.0_f64, 0.0_f64, [0.0_f64; 3]);
    for (i, t) in taps.iter().enumerate() {
      let tap_weight = if i == 0 { 1.0 } else { 0.5 };
      let a = f64::from(t[3].clamp(0.0, 1.0));
      weight += tap_weight;
      alpha_weight += tap_weight * a;
      if a > 0.0001 {
        let lin = [
          srgb_to_linear(t[0] / a as f32),
          srgb_to_linear(t[1] / a as f32),
          srgb_to_linear(t[2] / a as f32),
        ];
        for (s, v) in colour.iter_mut().zip(lin) {
          *s += tap_weight * a * f64::from(v);
        }
      }
    }
    let alpha = if weight > 0.0 {
      (alpha_weight / weight) as f32
    } else {
      0.0
    };
    let canvas = (alpha_weight > 0.0001)
      .then(|| colour.map(|c| (c / alpha_weight) as f32));
    (alpha, canvas)
  }
  /// Take one reading into the reservoir with SAI-style progressive absorption and persistence:
  /// - Absorption (pick_rate) is normalized per dab spacing so the brush gradually takes on
  ///   canvas colour over distance instead of snapping in a few pixels.
  /// - Persistence (hold) uses a non-linear retention curve modulated by pressure so light
  ///   strokes glide through mid-tones without immediately snapping back to foreground colour.
  fn apply_reading(
    &mut self,
    asking: Asking,
    alpha: f32,
    canvas: Option<[f32; 3]>,
  ) {
    let Asking {
      laid,
      own_alpha,
      bend,
      hold,
      mix_p,
      ..
    } = asking;
    let own = self.colour.map(srgb_to_linear);
    let chroma = |c: [f32; 3]| {
      let lab = linear_to_oklab(c);
      lab[1].hypot(lab[2])
    };
    let hold_clamped = hold.clamp(0.0, 1.0);
    // Non-linear persistence: high persistence keeps carried paint alive much longer,
    // and lighter pen pressure slows down foreground reload so you can linger on mid-tones.
    let pressure_reload = mix_p.clamp(0.05, 1.0).powf(1.4);
    let base_replenish =
      (1.0 - hold_clamped).powf(1.65) * SPACING * 1.45 * pressure_reload;
    let is_blank_canvas = match canvas {
      None => true,
      Some(c_lin) => {
        let (c, l) = (linear_to_oklab(c_lin), linear_to_oklab(laid));
        let distance = (c[0] - l[0]).hypot((c[1] - l[1]).hypot(c[2] - l[2]));
        distance < 0.025 && alpha <= own_alpha + 0.05
      }
    };
    if is_blank_canvas {
      // Gradual discharge back to foreground colour over blank canvas.
      let replenish = base_replenish.clamp(0.0, 0.35);
      let most = chroma(own).max(chroma(self.brush));
      self.brush =
        mix_saturated(self.brush, own, replenish, self.p.saturation, most);
      self.canvas_alpha *= 0.88;
      return;
    }
    let canvas = canvas.unwrap();
    // 1. Gently reload foreground colour first (restrained by persistence and light pressure).
    let wet_replenish = (base_replenish * 0.65).clamp(0.0, 0.25);
    let most_reload = chroma(own).max(chroma(self.brush));
    let reloaded = mix_saturated(
      self.brush,
      own,
      wet_replenish,
      self.p.saturation,
      most_reload,
    );
    // 2. Progressively absorb canvas colour scaled by spacing and canvas coverage (alpha),
    // preventing instant colour jumps when crossing colour boundaries.
    let pick_rate =
      (bend.clamp(0.0, 1.0) * SPACING * 1.65 * alpha.clamp(0.0, 1.0))
        .clamp(0.0, 0.45);
    let most_pick = chroma(reloaded).max(chroma(canvas));
    self.brush =
      mix_saturated(reloaded, canvas, pick_rate, self.p.saturation, most_pick);
    self.canvas_alpha += (alpha - self.canvas_alpha) * 0.35;
  }
  /// The colours under the dabs it asked about, in order: one reading per dab, eased into the
  /// reservoir dab by dab so the colour follows the hand without lagging in blocks.
  pub fn told(&mut self, told: &[[f32; 4]]) {
    for &tap in told {
      let Some(asking) = self.asking.first_mut() else {
        break;
      };
      asking.told.push(tap);
      if (asking.told.len() as u8) < asking.taps {
        continue;
      }
      let asking = self.asking.remove(0);
      let (alpha, canvas) = Self::read_taps(&asking.told);
      self.apply_reading(asking, alpha, canvas);
      self.canvas_seen = true;
    }
  }
  /// Lay the spline's tail.
  pub fn finish(&mut self) {
    let n = self.points.len();
    if n >= 3 {
      let seg = [
        self.points[n - 3],
        self.points[n - 2],
        self.points[n - 1],
        self.points[n - 1],
      ];
      self.segment(seg);
    }
  }
}
