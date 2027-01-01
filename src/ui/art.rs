//! Drawings of our own and what moves: rings, the rocket, the heartbeat.
use super::{gfx::*, *};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::core::Result;
use windows_numerics::{Matrix3x2, Vector2};

type P = (f32, f32);

fn v(p: P) -> Vector2 {
    Vector2 { x: p.0, y: p.1 }
}

/// A shape of curves, each with its two handles and its end. A straight side has its handles on its ends.
fn shape(ctx: &ID2D1DeviceContext, from: P, curves: &[[P; 3]], closed: bool) -> Result<ID2D1PathGeometry> {
    unsafe {
        let path = ctx.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(v(from), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        for [a, b, to] in curves {
            sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(*a), point2: v(*b), point3: v(*to) });
        }
        sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        sink.Close()?;
        Ok(path)
    }
}

fn round_ends(ctx: &ID2D1DeviceContext) -> Result<ID2D1StrokeStyle> {
    let ends = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1., ..Default::default() };
    unsafe { ctx.GetFactory()?.CreateStrokeStyle(&ends, None) }
}

/// Turned by `angle`, `zoom` times larger and with its origin at `at`.
pub(super) fn placed(at: P, angle: f32, zoom: f32) -> Matrix3x2 {
    let (s, c) = angle.sin_cos();
    Matrix3x2 { m11: c * zoom, m12: s * zoom, m21: -s * zoom, m22: c * zoom, m31: at.0, m32: at.1 }
}

/// The colors of the rocket.
const FLAME: Argb = Argb::rgb(0xFF7A33);
const SPARK: Argb = Argb::rgb(0xFFD166);

impl Ui {
    /// Something moves by itself: it is painted again at once, if anybody can see it.
    pub fn play(&mut self) {
        if self.motion {
            if self.visible { self.moving = true } else { self.wake_at(self.now + 500.) }
        }
    }

    /// Part of a circle, from `from` and `sweep` turns long (1 is all of it), starting at the top.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, radius: f32, from: f32, sweep: f32, w: f32, c: Argb) {
        let c = c.alpha(self.fade);
        let sweep = sweep.clamp(0., 1.);
        if c.a == 0 || sweep <= 0. {
            return;
        }
        let half = radius + w;
        let look = ("arc", [cx, cy, radius, from, sweep, w].map(f32::to_bits), (c.a, c.r, c.g, c.b));
        self.custom_as(rect(cx - half, cy - half, 2. * half, 2. * half), look, move |ctx| unsafe {
            let brush = ctx.CreateSolidColorBrush(&c.d2d(), None)?;
            // Pieces of an eighth of a turn or less, where a curve and a circle cannot be told apart.
            let n = (sweep * 8.).ceil().max(1.);
            let step = sweep / n * std::f32::consts::TAU;
            let k = 4. / 3. * (step / 4.).tan() * radius;
            let at = |a: f32| ((cx + radius * a.sin(), cy - radius * a.cos()), (a.cos(), a.sin()));
            let start = from * std::f32::consts::TAU;
            let curves: Vec<[P; 3]> = (0..n as usize)
                .map(|i| {
                    let ((x1, y1), d1) = at(start + step * i as f32);
                    let ((x2, y2), d2) = at(start + step * (i + 1) as f32);
                    [(x1 + d1.0 * k, y1 + d1.1 * k), (x2 - d2.0 * k, y2 - d2.1 * k), (x2, y2)]
                })
                .collect();
            let path = shape(ctx, at(start).0, &curves, false)?;
            ctx.DrawGeometry(&path, &brush, w, &round_ends(ctx)?);
            Ok(())
        });
    }

    /// A ring that turns while something is being done, with an icon in it that breathes.
    pub fn busy_ring(&mut self, cx: f32, cy: f32, radius: f32, w: f32, glyph: Option<char>) {
        let (track, accent) = (self.th.strong_line.alpha(0.25), self.th.accent);
        self.arc(cx, cy, radius, 0., 1., w, track);
        let t = if self.motion { (self.now / 1100.).fract() as f32 } else { 0. };
        // It stretches and shrinks as it turns.
        let long = 0.22 + 0.16 * (t * std::f32::consts::TAU).sin();
        self.arc(cx, cy, radius, t, long, w, accent);
        if let Some(g) = glyph {
            let beat = if self.motion { 1. + 0.05 * ((self.now / 420.).sin() as f32) } else { 1. };
            self.glyph(g, radius * 0.85, cx, cy, self.th.ink, 0., beat);
        }
        self.play();
    }

    #[allow(clippy::too_many_arguments)]
    /// A ring all around with an icon, which pops in when `id` is played.
    pub fn done_ring(&mut self, id: Id, cx: f32, cy: f32, radius: f32, w: f32, glyph: char, c: Argb) {
        let t = self.anim(id, 1., 420.);
        self.fill(rect(cx - radius, cy - radius, 2. * radius, 2. * radius), radius, c.alpha(0.12 * t));
        self.arc(cx, cy, radius, 0., t, w, c);
        // A little past its size and back.
        let pop = t + 0.25 * (t * std::f32::consts::PI).sin();
        self.glyph(glyph, radius * 0.85, cx, cy, c, 0., pop);
    }

    /// An icon turned and resized around its middle.
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(&mut self, glyph: char, size: f32, cx: f32, cy: f32, c: Argb, angle: f32, zoom: f32) {
        if angle == 0. && (zoom - 1.).abs() < 0.001 {
            return self.icon(glyph, size, cx, cy, c);
        }
        let l = self.text.layout(glyph.encode_utf8(&mut [0; 4]), Style { font: Font::Icon, size, weight: 400, wrap: Wrap::No }, 100.);
        let half = (l.w.max(l.h) * zoom * 0.8).max(1.);
        self.push(rect(cx - half, cy - half, 2. * half, 2. * half), Cmd::Turned { at: (cx, cy), half, l, c: c.alpha(self.fade), angle, zoom });
    }

    /// Our rocket, pointing to the right before it is turned. `flame` is how much it burns, from 0 to 1.
    pub fn rocket(&mut self, cx: f32, cy: f32, size: f32, angle: f32, flame: f32) {
        let fade = self.fade;
        let (body, glass) = match (self.th.contrast, self.th.dark) {
            (true, _) => (self.th.ink, self.th.back),
            (_, true) => (Argb::rgb(0xF2F6FC), Argb::rgb(0x2F6FED)),
            _ => (Argb::rgb(0x4A5A75), Argb::rgb(0xBFE0FF)),
        };
        let fin = if self.th.contrast { self.th.ink } else { FLAME };
        let half = size * 1.7;
        let look = ("rocket", [cx, cy, size, angle, flame, fade].map(f32::to_bits), (body.r, body.g, body.b));
        self.custom_as(rect(cx - half, cy - half, 2. * half, 2. * half), look, move |ctx| unsafe {
            let brush = ctx.CreateSolidColorBrush(&body.alpha(fade).d2d(), None)?;
            let line = |a: P, b: P| [a, b, b];
            let mut before = Matrix3x2::default();
            ctx.GetTransform(&mut before);
            ctx.SetTransform(&placed((cx, cy), angle, size / 2.));
            let fill = |c: Argb, from: P, curves: &[[P; 3]]| -> Result<()> {
                brush.SetColor(&c.alpha(fade).d2d());
                ctx.FillGeometry(&shape(ctx, from, curves, true)?, &brush, None::<&ID2D1Brush>);
                Ok(())
            };
            let drawn = (|| {
                for (c, wide, long) in [(FLAME, 0.24, 0.95), (SPARK, 0.13, 0.55)] {
                    if flame > 0. {
                        let tip = (-0.6 - long * flame, 0.);
                        fill(c, (-0.55, -wide), &[[(-0.8, -wide * 1.3), (tip.0 + 0.15, -0.05), tip], [(tip.0 + 0.15, 0.05), (-0.8, wide * 1.3), (-0.55, wide)]])?;
                    }
                }
                for s in [-1., 1.] {
                    fill(fin, (0., 0.3 * s), &[[(-0.2, 0.7 * s), (-0.5, 0.78 * s), (-0.85, 0.74 * s)], [(-0.75, 0.55 * s), (-0.65, 0.4 * s), (-0.58, 0.2 * s)]])?;
                }
                fill(body, (1., 0.), &[[(0.65, -0.42), (0., -0.46), (-0.6, -0.27)], line((-0.6, -0.27), (-0.6, 0.27)), [(0., 0.46), (0.65, 0.42), (1., 0.)]])?;
                fill(fin, (1., 0.), &[[(0.88, -0.14), (0.74, -0.24), (0.6, -0.29)], [(0.66, -0.1), (0.66, 0.1), (0.6, 0.29)], [(0.74, 0.24), (0.88, 0.14), (1., 0.)]])?;
                brush.SetColor(&glass.alpha(fade).d2d());
                ctx.FillEllipse(&D2D1_ELLIPSE { point: v((0.2, 0.)), radiusX: 0.17, radiusY: 0.17 }, &brush);
                Ok(())
            })();
            ctx.SetTransform(&before);
            drawn
        });
    }

    /// The line of a heartbeat across `r`, drawn as far as `t`, with a dot at its end while it moves.
    pub fn heartbeat(&mut self, r: Rect, t: f32, c: Argb) {
        // Of the width, and of the height from the middle.
        const BEAT: [P; 10] = [(0., 0.), (0.26, 0.), (0.32, -0.22), (0.38, 0.), (0.44, 0.12), (0.52, -1.), (0.6, 0.85), (0.66, 0.), (0.76, -0.16), (1., 0.)];
        let at = |p: P| (r.x + p.0 * r.w, r.cy() + p.1 * r.h / 2.);
        for pair in BEAT.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= a.0 {
                break;
            }
            let part = ((t - a.0) / (b.0 - a.0)).min(1.);
            let end = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
            self.line(at(a), at(end), c, 2.);
            if part < 1. {
                let (x, y) = at(end);
                self.fill(rect(x - 3.5, y - 3.5, 7., 7.), 3.5, c);
            }
        }
    }

    /// The color of an icon: blue, as much as `t` says, with the pointer on what it stands for.
    pub fn lit(&self, t: f32) -> Argb {
        if self.th.contrast { self.th.ink } else { self.th.ink.mix(self.th.accent, t) }
    }

    /// What a surface shows under the pointer and when it is pressed.
    pub fn touch(&mut self, id: Id, r: Rect, radius: f32, st: State) {
        let (h, p) = (self.anim(id_of(id, "hover"), st.hover as u8 as f32, 140.), self.anim(id_of(id, "press"), st.press as u8 as f32, 90.));
        if h > 0. {
            let (hover, press) = (self.th.hover, self.th.press);
            self.fill(r, radius, hover.alpha(h).mix(press, p));
            let line = self.th.accent.alpha(0.45 * h * (1. - 0.5 * p));
            self.stroke(r, radius, line, 1.);
        }
    }
}
