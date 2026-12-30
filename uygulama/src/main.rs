#![windows_subsystem = "windows"]
//! Ekran Kalemi: ekranda ne açıksa üstüne çizer, ok koyar, büyütür.

mod cizim;
mod tahta;

use corseus_ortak::{
    depo::{bitti, Depo, Is},
    dil::iki,
    dosya::{self, Neyi},
    egui::{self, pos2, vec2, Align2, Color32, Rounding, Id, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType},
    kabuk::{self, Bilgi, Kabuk, Uygulama},
    tema::{self, kalin, yazi, Tur},
    ton,
    tus::{self, Kisayol, Kisayollar},
    win,
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{channel, Receiver},
        Arc,
    },
};
use tahta::{Olay, Tahta, TahtaAyar};

static BILGI: Bilgi = Bilgi {
    kimlik: "EkranKalemi",
    ad: ("Ekran Kalemi", "Screen Pen"),
    surum: env!("CARGO_PKG_VERSION"),
    simge: include_bytes!(concat!(env!("OUT_DIR"), "/simge64.rgba")),
    takim: [0xFFFFFF, 0xF6F1E2, 0xFFFFFF, 0xF6EFD9, 0xE2D8BC, 0x2A2418, 0x6B6250, 0x8A6100, 0x744F00, 0xF5C542, 0x5A3E00],
    boy: [840.0, 580.0],
    en_az: [760.0, 540.0],
    tepsili: true,
    yazilar: &[],
};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Ayar {
    kisayol: Kisayol,
    tahta: TahtaAyar,
}
impl Default for Ayar {
    fn default() -> Self {
        Ayar { kisayol: Kisayol::yeni(true, true, false, 0x44), tahta: TahtaAyar::default() }
    }
}

struct Program {
    d: Depo<Ayar>,
    tahta: Tahta,
    olay: Receiver<Olay>,
    /// Çizime pencereden geçildi: bitince pencere geri gelir.
    pencereden: Arc<AtomicBool>,
    kisayollar: Kisayollar,
    kisayol_var: Option<bool>,
    klasor: Option<Is<Vec<PathBuf>>>,
    son_resim: Option<PathBuf>,
}

fn main() {
    kabuk::calistir(&BILGI, |k| {
        let d: Depo<Ayar> = Depo::ac(k.veri.join("secim.json"));
        let (g, olay) = channel();
        let pencereden = Arc::new(AtomicBool::new(false));
        let (c, p, h) = (k.ctx.clone(), pencereden.clone(), k.sahip);
        let tahta = Tahta::kur(d.tahta.clone(), move |o| {
            let b = matches!(o, Olay::Bitti);
            let _ = g.send(o);
            let geldi = b && p.swap(false, Relaxed);
            if geldi {
                win::one_getir(h);
            }
            c.request_repaint();
            geldi
        });
        let mut p = Program { d, tahta, olay, pencereden, kisayollar: Kisayollar::kur(|_| tahta::dugmele()), kisayol_var: None, klasor: None, son_resim: None };
        p.kisayol_kur();
        p
    });
}

impl Program {
    fn kisayol_kur(&mut self) {
        let k = self.d.kisayol;
        self.kisayol_var = Some(self.kisayollar.ayarla(1, Some(k)));
    }
    fn olaylar(&mut self, k: Option<&mut Kabuk>) {
        let mut hata = false;
        while let Ok(o) = self.olay.try_recv() {
            match o {
                Olay::Ayar(a) => self.d.yaz().tahta = a,
                Olay::Resim(Some(y)) => self.son_resim = Some(y),
                Olay::Resim(None) => hata = true,
                Olay::Bitti => {}
            }
        }
        if let (true, Some(k)) = (hata, k) {
            k.soyle(iki("Resim kaydedilemedi. Ayarlardan başka bir klasör seç.", "Could not save the picture. Choose another folder in Settings."));
        }
    }
    fn basla(&mut self, k: &Kabuk) {
        self.pencereden.store(true, Relaxed);
        win::gizle(k.sahip);
        tahta::dugmele();
    }
    /// Sarı kalemlik: kalemlerin rengi buradan değişir.
    fn kalemlik(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, Rounding { nw: 22.0, sw: 22.0, ne: 0.0, se: 0.0 }, Color32::from_rgb(245, 197, 66));
        p.text(pos2(r.left() + 26.0, r.top() + 30.0), Align2::LEFT_CENTER, iki("Kalemlerin", "Your pens"), kalin(17.0), Color32::from_rgb(42, 36, 24));
        let mut a = self.d.tahta.clone();
        for i in 0..5 {
            let y = r.top() + 58.0 + i as f32 * 48.0;
            let k = Rect::from_min_max(pos2(r.left() + 24.0, y), pos2(r.right(), y + 38.0));
            let c = ui.interact(k, Id::new(("kalem", i)), Sense::click());
            let ac = Id::new(("renk", i));
            let secik = ui.memory(|m| m.is_popup_open(ac));
            let t = ui.ctx().animate_bool(c.id, c.hovered() || c.has_focus() || secik);
            let g = Rect::from_min_max(pos2(k.left() - 44.0 * t, k.top()), k.max);
            let renk = ton::renk(a.kalemler[i]);
            p.rect_filled(g.translate(vec2(0.0, 3.0)), Rounding { nw: 19.0, sw: 19.0, ne: 0.0, se: 0.0 }, Color32::from_black_alpha(40));
            p.rect_filled(g, Rounding { nw: 19.0, sw: 19.0, ne: 0.0, se: 0.0 }, renk);
            p.rect_filled(Rect::from_min_size(pos2(g.left() + 42.0, g.top()), vec2(5.0, g.height())), 0.0, Color32::from_white_alpha(130));
            p.text(pos2(g.left() + 60.0, g.center().y), Align2::LEFT_CENTER, format!("{}", i + 1), kalin(15.0), if renk.r() as u32 * 3 + renk.g() as u32 * 6 + renk.b() as u32 > 1500 { Color32::from_rgb(42, 36, 24) } else { Color32::WHITE });
            c.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{} {}", iki("Kalem", "Pen"), i + 1)));
            if c.clicked() {
                ui.memory_mut(|m| m.toggle_popup(ac));
            }
            egui::popup::popup_below_widget(ui, ac, &c, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_width(250.0);
                ui.push_id(i, |ui| {
                    if let Some(x) = ton::tek_renk(ui, &format!("{} {}", iki("Kalem", "Pen"), i + 1), a.kalemler[i]) {
                        a.kalemler[i] = x;
                    }
                });
            });
            c.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(iki("Rengini değiştir", "Change its color"));
        }
        if a != self.d.tahta {
            self.d.yaz().tahta = a.clone();
            self.tahta.ayarla(a);
        }
        let alt = Rect::from_min_max(pos2(r.left() + 20.0, r.top() + 310.0), r.max - vec2(12.0, 16.0));
        ui.allocate_new_ui(UiBuilder::new().max_rect(alt), |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for (t, m) in [("1 - 5", iki("Kalem seç", "Pick a pen")), (iki("Tekerlek", "Wheel"), iki("Kalınlık", "Thickness")), ("Shift", iki("Düz çizgi", "Straight line")), ("Ctrl+Z", iki("Geri al", "Undo")), ("Ctrl+S", iki("Resmini kaydet", "Save picture")), ("Delete", iki("Hepsini sil", "Clear all")), ("Esc", iki("Bitir", "Finish"))] {
                let (s, _) = ui.allocate_exact_size(vec2(ui.available_width(), 19.0), Sense::hover());
                let p = ui.painter();
                let c = Color32::from_rgb(42, 36, 24);
                p.text(s.left_center(), Align2::LEFT_CENTER, t, kalin(13.0), c);
                p.text(s.left_center() + vec2(72.0, 0.0), Align2::LEFT_CENTER, m, yazi(13.0), c);
            }
        });
    }
}

/// Beyaz alandaki örnek çizimler: kırmızı ok ve mavi daire.
fn ornek(ui: &Ui, r: Rect, k: &[u32; 5]) {
    let p = ui.painter();
    let n = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + r.height() * y);
    let (a, b) = (Stroke::new(8.0_f32, ton::renk(k[0])), Stroke::new(7.0_f32, ton::renk(k[1])));
    p.add(Shape::Path(egui::epaint::PathShape {
        points: (0..=60).map(|i| {
            let t = i as f32 / 60.0;
            let (u, v) = (1.0 - t, t);
            n(u * u * 0.06 + 2.0 * u * v * 0.24 + v * v * 0.5, u * u * 0.92 + 2.0 * u * v * 0.1 + v * v * 0.66)
        }).collect(),
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: a.into(),
    }));
    let u = n(0.5, 0.66);
    p.line_segment([u, u + vec2(-34.0, 4.0)], a);
    p.line_segment([u, u + vec2(-6.0, -34.0)], a);
    p.circle_filled(u, 4.0, a.color);
    p.add(Shape::ellipse_stroke(n(0.76, 0.42), vec2(r.width() * 0.17, r.height() * 0.24), b));
}

impl Uygulama for Program {
    fn her_kare(&mut self, k: &mut Kabuk) {
        self.olaylar(Some(k));
        self.d.tik(&k.ctx);
        if let Some(v) = bitti(&mut self.klasor, &k.ctx) {
            if let Some(y) = v.into_iter().next() {
                let a = &mut self.d.yaz().tahta;
                a.klasor = Some(y);
                self.tahta.ayarla(a.clone());
            }
        }
        // Yeni kısayol seçilirken eskisi çalışmasın.
        if tus::dinliyor(&k.ctx) {
            if self.kisayol_var.take().is_some() {
                self.kisayollar.ayarla(1, None);
            }
        } else if self.kisayol_var.is_none() {
            self.kisayol_kur();
            if self.kisayol_var == Some(false) {
                k.soyle(iki("Bu kısayolu başka bir program kullanıyor. Başka bir tane seç.", "Another app uses this shortcut. Choose a different one."));
            }
        }
    }
    fn ciz(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let r = ui.max_rect();
        let kutu = Rect::from_min_max(pos2(r.right() - 250.0, r.top() + 20.0), pos2(r.right(), r.bottom() - 20.0));
        let sol = Rect::from_min_max(r.min + vec2(32.0, 26.0), pos2(kutu.left() - 56.0, r.bottom() - 26.0));
        let orn = Rect::from_min_max(pos2(sol.left(), sol.top() + 130.0), pos2(sol.right(), sol.bottom() - 116.0));
        ornek(ui, orn, &self.d.tahta.kalemler);
        self.kalemlik(ui, kutu);
        ui.allocate_new_ui(UiBuilder::new().max_rect(sol), |ui| {
            ui.label(RichText::new(iki("Ekranında ne açıksa üstüne çiz.", "Draw on top of anything on your screen.")).font(kalin(25.0)).color(ton::yazi()));
            ui.add_space(4.0);
            ui.label(RichText::new(iki("Sunum, ders, video görüşmesi… Altındaki program açık kalır, çizim onun üstünde durur.", "Slides, lessons, video calls… Your apps stay open and the drawing sits on top.")).font(yazi(15.0)).color(ton::sonuk()));
        });
        let alt = Rect::from_min_max(pos2(sol.left(), sol.bottom() - 96.0), sol.max);
        ui.allocate_new_ui(UiBuilder::new().max_rect(alt), |ui| {
            ui.horizontal(|ui| {
                if tema::dugme(ui, "", iki("Çizmeye başla", "Start drawing"), Tur::Ana, 52.0, 210.0).clicked() {
                    self.basla(k);
                }
                ui.add_space(6.0);
                k.ayar_dugmesi(ui, 44.0);
            });
            ui.add_space(8.0);
            let (m, c) = if self.kisayol_var == Some(false) {
                (iki("Kısayolu başka bir program kullanıyor. Ayarlardan değiştir.", "Another app uses the shortcut. Change it in Settings.").to_string(), Color32::from_rgb(190, 50, 30))
            } else {
                (corseus_ortak::ikif!("Her yerden: {}", "From anywhere: {}", self.d.kisayol.adi()), ton::sonuk())
            };
            ui.label(RichText::new(m).font(yazi(14.0)).color(c));
        });
        if let Some(y) = self.son_resim.clone() {
            let y_ = Rect::from_min_max(pos2(sol.right() - 150.0, alt.top() + 4.0), pos2(sol.right(), alt.top() + 48.0));
            ui.allocate_new_ui(UiBuilder::new().max_rect(y_), |ui| {
                if tema::dugme(ui, "", iki("Son resmi göster", "Show last picture"), Tur::Yan, 44.0, 150.0).clicked() {
                    dosya::goster(&y);
                }
            });
        }
    }
    fn ayarlar(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let v = self.d.kisayol;
        if let Some(y) = tus::satir(ui, iki("Çizim kısayolu", "Drawing shortcut"), iki("Her programın içindeyken başlatır ve bitirir.", "Starts and finishes drawing inside any app."), v) {
            self.d.yaz().kisayol = y;
            self.kisayol_var = None;
        }
        let mut sol = self.d.tahta.sol;
        if kabuk::satir_anahtar(ui, &mut sol, iki("Kalemlik solda dursun", "Keep the pencil case on the left"), iki("Çizerken üstünden tutup da taşıyabilirsin.", "You can also drag it by its top while drawing.")) {
            let a = &mut self.d.yaz().tahta;
            a.sol = sol;
            self.tahta.ayarla(a.clone());
        }
        ui.horizontal(|ui| {
            ui.set_min_height(46.0);
            if tema::dugme(ui, "", iki("Resim klasörü", "Picture folder"), Tur::Yan, 36.0, 0.0).clicked() && self.klasor.is_none() {
                self.klasor = Some(k.sec(iki("Resimler nereye kaydedilsin?", "Where should pictures go?"), ("", ""), Neyi::Klasor));
            }
            let y = self.d.tahta.klasor.clone().unwrap_or_else(tahta::resim_klasoru);
            ui.add(egui::Label::new(RichText::new(y.display().to_string()).font(yazi(13.0)).color(ton::sonuk())).truncate());
        });
    }
    fn birak(&mut self) {
        self.olaylar(None);
        self.d.simdi();
    }
}