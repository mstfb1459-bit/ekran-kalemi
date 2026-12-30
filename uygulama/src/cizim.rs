//! Çizimlerin kendisi: kalem, ok, kutu, daire, yazı. Renkler BGRA yüzeye doğrudan yazılır.
use ab_glyph::{Font, FontVec, OutlineCurve};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Rect, Stroke, Transform};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arac {
    Kalem,
    Fosfor,
    Ok,
    Kutu,
    Daire,
    Yazi,
    Silgi,
    Buyut,
}

#[derive(Clone)]
pub struct Cizgi {
    pub arac: Arac,
    pub renk: u32,
    pub kalin: f32,
    pub n: Vec<(f32, f32)>,
    pub metin: String,
}

/// Sol, üst, sağ, alt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alan(pub i32, pub i32, pub i32, pub i32);
impl Alan {
    pub fn birlesik(self, b: Alan) -> Alan {
        Alan(self.0.min(b.0), self.1.min(b.1), self.2.max(b.2), self.3.max(b.3))
    }
    pub fn icinde(self, en: i32, boy: i32) -> Option<Alan> {
        let a = Alan(self.0.max(0), self.1.max(0), self.2.min(en), self.3.min(boy));
        (a.0 < a.2 && a.1 < a.3).then_some(a)
    }
    pub fn kesisir(self, b: Alan) -> bool {
        self.0 < b.2 && b.0 < self.2 && self.1 < b.3 && b.1 < self.3
    }
}

pub fn boya(renk: u32, alfa: u8) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    // Yüzey BGRA olduğu için kırmızı ile mavi yer değiştirir.
    p.set_color(Color::from_rgba8(renk as u8, (renk >> 8) as u8, (renk >> 16) as u8, alfa));
    p
}
pub fn kalem(kalin: f32) -> Stroke {
    Stroke { width: kalin, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
}
pub fn yuvarlak(x: f32, y: f32, en: f32, boy: f32, r: [f32; 4]) -> Path {
    // Köşeler: sol üst, sağ üst, sağ alt, sol alt.
    let k = 0.5523;
    let (a, b) = (x + en, y + boy);
    let mut p = PathBuilder::new();
    p.move_to(x + r[0], y);
    p.line_to(a - r[1], y);
    p.cubic_to(a - r[1] * (1.0 - k), y, a, y + r[1] * (1.0 - k), a, y + r[1]);
    p.line_to(a, b - r[2]);
    p.cubic_to(a, b - r[2] * (1.0 - k), a - r[2] * (1.0 - k), b, a - r[2], b);
    p.line_to(x + r[3], b);
    p.cubic_to(x + r[3] * (1.0 - k), b, x, b - r[3] * (1.0 - k), x, b - r[3]);
    p.line_to(x, y + r[0]);
    p.cubic_to(x, y + r[0] * (1.0 - k), x + r[0] * (1.0 - k), y, x + r[0], y);
    p.close();
    p.finish().unwrap()
}

/// Metnin eni (en uzun satır) ve satır sayısı.
pub fn metin_olc(f: &FontVec, metin: &str, boy: f32) -> (f32, usize) {
    let o = boy / f.units_per_em().unwrap_or(2048.0);
    let en = metin.split('\n').map(|s| s.chars().map(|c| f.h_advance_unscaled(f.glyph_id(c)) * o).sum::<f32>()).fold(0.0, f32::max);
    (en, metin.split('\n').count())
}
/// (x, y) ilk satırın sol üstü.
pub fn metin_yolu(f: &FontVec, metin: &str, boy: f32, x: f32, y: f32) -> Option<Path> {
    let o = boy / f.units_per_em().unwrap_or(2048.0);
    let mut p = PathBuilder::new();
    let mut taban = y + boy;
    for s in metin.split('\n') {
        let mut x = x;
        for c in s.chars() {
            let g = f.glyph_id(c);
            if let Some(d) = f.outline(g) {
                let n = |q: ab_glyph::Point| (x + q.x * o, taban - q.y * o);
                let mut son = None;
                for e in d.curves {
                    let (bas, bit) = match &e {
                        OutlineCurve::Line(a, b) => (*a, *b),
                        OutlineCurve::Quad(a, _, b) => (*a, *b),
                        OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
                    };
                    if son != Some(bas) {
                        let (a, b) = n(bas);
                        p.move_to(a, b);
                    }
                    let (bx, by) = n(bit);
                    match e {
                        OutlineCurve::Line(..) => p.line_to(bx, by),
                        OutlineCurve::Quad(_, k, _) => {
                            let k = n(k);
                            p.quad_to(k.0, k.1, bx, by)
                        }
                        OutlineCurve::Cubic(_, k, l, _) => {
                            let (k, l) = (n(k), n(l));
                            p.cubic_to(k.0, k.1, l.0, l.1, bx, by)
                        }
                    }
                    son = Some(bit);
                }
            }
            x += f.h_advance_unscaled(g) * o;
        }
        taban += boy * 1.3;
    }
    p.finish()
}

fn uzaklik(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let u = dx * dx + dy * dy;
    let t = if u < 1e-3 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / u).clamp(0.0, 1.0) };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

impl Cizgi {
    pub fn yazi_boyu(&self) -> f32 {
        14.0 + self.kalin * 3.5
    }
    fn uclar(&self) -> ((f32, f32), (f32, f32)) {
        (self.n[0], *self.n.last().unwrap())
    }
    fn ok_basi(&self) -> f32 {
        let (a, b) = self.uclar();
        (12.0 + self.kalin * 3.0).min((b.0 - a.0).hypot(b.1 - a.1) * 0.6)
    }
    /// Kaplayabileceği en geniş alan.
    pub fn alan(&self, f: &FontVec) -> Alan {
        self.alan_son(0, f)
    }
    /// `bas`tan sonraki noktaların kapladığı alan (canlı kalemde yalnız yeni parça).
    pub fn alan_son(&self, bas: usize, f: &FontVec) -> Alan {
        if self.arac == Arac::Yazi {
            let b = self.yazi_boyu();
            let (en, satir) = metin_olc(f, &self.metin, b);
            let (x, y) = self.n[0];
            return Alan((x - b * 0.3) as i32 - 2, y as i32 - 2, (x + en + b * 0.5) as i32 + 4, (y + b * 1.3 * satir as f32 + b * 0.4) as i32 + 4);
        }
        let p = self.kalin / 2.0 + 3.0 + if self.arac == Arac::Ok { 12.0 + self.kalin * 3.0 } else { 0.0 };
        let (mut a, mut b, mut c, mut d) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for n in &self.n[bas.min(self.n.len() - 1)..] {
            (a, b, c, d) = (a.min(n.0), b.min(n.1), c.max(n.0), d.max(n.1));
        }
        Alan((a - p).floor() as i32, (b - p).floor() as i32, (c + p).ceil() as i32, (d + p).ceil() as i32)
    }
    /// Silgi buraya dokundu mu?
    pub fn degdi(&self, p: (f32, f32), f: &FontVec) -> bool {
        let y = self.kalin / 2.0 + 9.0;
        let (a, b) = self.uclar();
        match self.arac {
            Arac::Yazi => {
                let s = self.alan(f);
                (s.0 as f32..s.2 as f32).contains(&p.0) && (s.1 as f32..s.3 as f32).contains(&p.1)
            }
            Arac::Kutu => [(a, (b.0, a.1)), ((b.0, a.1), b), (b, (a.0, b.1)), ((a.0, b.1), a)].iter().any(|(i, j)| uzaklik(p, *i, *j) < y),
            Arac::Daire => {
                let (rx, ry) = (((b.0 - a.0) / 2.0).abs().max(1.0), ((b.1 - a.1) / 2.0).abs().max(1.0));
                let (x, z) = (p.0 - (a.0 + b.0) / 2.0, p.1 - (a.1 + b.1) / 2.0);
                let u = (x / rx).hypot(z / ry);
                u > 1e-3 && x.hypot(z) * (1.0 - 1.0 / u).abs() < y
            }
            _ => self.n.len() == 1 && uzaklik(p, a, a) < y || self.n.windows(2).any(|n| uzaklik(p, n[0], n[1]) < y),
        }
    }
    /// Çizimi, sol üstü (ox, oy) olan parçaya işler.
    pub fn ciz(&self, pm: &mut PixmapMut, ox: f32, oy: f32, f: &FontVec, imlec: bool) {
        let t = Transform::from_translate(-ox, -oy);
        let b = boya(self.renk, if self.arac == Arac::Fosfor { 110 } else { 255 });
        let k = kalem(self.kalin);
        let (s, e) = self.uclar();
        match self.arac {
            Arac::Kalem | Arac::Fosfor => {
                let mut p = PathBuilder::new();
                if self.n.iter().all(|n| *n == s) {
                    p.push_circle(s.0, s.1, self.kalin / 2.0);
                    pm.fill_path(&p.finish().unwrap(), &b, FillRule::Winding, t, None);
                    return;
                }
                p.move_to(s.0, s.1);
                for w in self.n.windows(2).skip(1) {
                    p.quad_to(w[0].0, w[0].1, (w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
                }
                p.line_to(e.0, e.1);
                if let Some(p) = p.finish() {
                    pm.stroke_path(&p, &b, &k, t, None);
                }
            }
            Arac::Ok => {
                let u = (e.0 - s.0).hypot(e.1 - s.1);
                if u < 2.0 {
                    return;
                }
                let (dx, dy, h) = ((e.0 - s.0) / u, (e.1 - s.1) / u, self.ok_basi());
                let g = (e.0 - dx * h * 0.8, e.1 - dy * h * 0.8);
                let mut p = PathBuilder::new();
                p.move_to(s.0, s.1);
                p.line_to(g.0, g.1);
                if let Some(p) = p.finish() {
                    pm.stroke_path(&p, &b, &k, t, None);
                }
                let mut p = PathBuilder::new();
                let (kx, ky) = (e.0 - dx * h, e.1 - dy * h);
                p.move_to(e.0, e.1);
                p.line_to(kx - dy * h * 0.55, ky + dx * h * 0.55);
                p.line_to(g.0, g.1);
                p.line_to(kx + dy * h * 0.55, ky - dx * h * 0.55);
                p.close();
                if let Some(p) = p.finish() {
                    pm.fill_path(&p, &b, FillRule::Winding, t, None);
                    pm.stroke_path(&p, &b, &kalem(2.0), t, None);
                }
            }
            Arac::Kutu | Arac::Daire => {
                let (x, y, w, h) = (s.0.min(e.0), s.1.min(e.1), (s.0 - e.0).abs(), (s.1 - e.1).abs());
                if w < 1.0 && h < 1.0 {
                    return;
                }
                let p = if self.arac == Arac::Kutu {
                    let r = self.kalin.min(w / 2.0).min(h / 2.0);
                    Some(yuvarlak(x, y, w, h, [r; 4]))
                } else {
                    Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)).and_then(PathBuilder::from_oval)
                };
                if let Some(p) = p {
                    pm.stroke_path(&p, &b, &k, t, None);
                }
            }
            Arac::Yazi => {
                let boy = self.yazi_boyu();
                if let Some(p) = metin_yolu(f, &self.metin, boy, s.0, s.1) {
                    pm.fill_path(&p, &b, FillRule::Winding, t, None);
                }
                if imlec {
                    let (son, satir) = (self.metin.rsplit('\n').next().unwrap_or(""), self.metin.split('\n').count() - 1);
                    let x = s.0 + metin_olc(f, son, boy).0 + 2.0;
                    let y = s.1 + satir as f32 * boy * 1.3 + boy * 0.15;
                    let mut p = PathBuilder::new();
                    p.move_to(x, y);
                    p.line_to(x, y + boy * 1.05);
                    pm.stroke_path(&p.finish().unwrap(), &b, &kalem(2.0), t, None);
                }
            }
            Arac::Silgi | Arac::Buyut => {}
        }
    }
}

#[cfg(test)]
mod dene {
    use super::*;
    #[test]
    fn silgi_ve_alan() {
        let f = FontVec::try_from_vec(std::fs::read(r"C:\Windows\Fonts\seguisb.ttf").unwrap()).unwrap();
        let c = |arac, n: &[(f32, f32)]| Cizgi { arac, renk: 0xE0312B, kalin: 6.0, n: n.to_vec(), metin: "Şu\nöğe".into() };
        let k = c(Arac::Kutu, &[(10.0, 10.0), (210.0, 110.0)]);
        assert!(k.degdi((10.0, 60.0), &f) && !k.degdi((110.0, 60.0), &f));
        let d = c(Arac::Daire, &[(0.0, 0.0), (200.0, 100.0)]);
        assert!(d.degdi((200.0, 50.0), &f) && d.degdi((100.0, 0.0), &f) && !d.degdi((100.0, 50.0), &f));
        assert!(c(Arac::Kalem, &[(5.0, 5.0)]).degdi((8.0, 8.0), &f));
        // Her çizim kendi alanının dışına taşmamalı.
        for a in [Arac::Kalem, Arac::Fosfor, Arac::Ok, Arac::Kutu, Arac::Daire, Arac::Yazi] {
            for n in [[(100.0, 100.0), (180.0, 140.0), (300.0, 260.0)], [(300.0, 200.0), (200.0, 90.0), (120.0, 200.0)]] {
                let c = c(a, &n);
                let mut p = tiny_skia::Pixmap::new(400, 400).unwrap();
                c.ciz(&mut p.as_mut(), 0.0, 0.0, &f, true);
                let s = c.alan(&f);
                let mut say = 0;
                for (i, q) in p.pixels().iter().enumerate() {
                    if q.alpha() > 0 {
                        say += 1;
                        let (x, y) = (i as i32 % 400, i as i32 / 400);
                        assert!(x >= s.0 && x < s.2 && y >= s.1 && y < s.3, "{a:?} taştı {x},{y} {s:?}");
                    }
                }
                assert!(say > 100, "{a:?} boş");
            }
        }
    }
}