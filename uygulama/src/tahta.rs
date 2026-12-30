//! Ekranın üstündeki saydam tahta ile kenardaki kalemlik. Kendi iş parçacığında, egui'den bağımsız çalışır.
use crate::cizim::{boya, kalem, metin_olc, metin_yolu, yuvarlak, Alan, Arac, Cizgi};
use ab_glyph::FontVec;
use corseus_ortak::{dil::iki, win::genis};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::{null, null_mut},
    rc::Rc,
    sync::{
        atomic::{AtomicIsize, Ordering::SeqCst},
        Arc, Mutex,
    },
};
use tiny_skia::{FillRule, PathBuilder, PixmapMut, Transform};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const KALINLIK: [f32; 3] = [4.0, 8.0, 14.0];

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct TahtaAyar {
    pub kalemler: [u32; 5],
    pub renk: usize,
    pub kalin: usize,
    pub sol: bool,
    /// Kalemliğin yüksekliği: 0 üst, 1 alt.
    pub yer: f32,
    pub klasor: Option<PathBuf>,
}
impl Default for TahtaAyar {
    fn default() -> Self {
        TahtaAyar { kalemler: [0xE0312B, 0x1F6FE0, 0x1F9D55, 0xFFD400, 0x222222], renk: 0, kalin: 1, sol: false, yer: 0.5, klasor: None }
    }
}

pub enum Olay {
    Ayar(TahtaAyar),
    Bitti,
    Resim(Option<PathBuf>),
}
type Haber = Arc<dyn Fn(Olay) -> bool + Send + Sync>;

const DUGMELE: u32 = WM_APP + 1;
const BITIR: u32 = WM_APP + 2;
const AYARLA: u32 = WM_APP + 3;
const CIK: u32 = WM_APP + 4;
const RESIM_BITTI: u32 = WM_APP + 5;

static MERKEZ: AtomicIsize = AtomicIsize::new(0);

/// Tahtanın dışarıdan tutulan ucu.
pub struct Tahta {
    ayar: Arc<Mutex<TahtaAyar>>,
    is: Option<std::thread::JoinHandle<()>>,
}
fn yolla(m: u32) {
    unsafe { PostMessageW(MERKEZ.load(SeqCst) as HWND, m, 0, 0) };
}
/// Kısayol: kapalıysa açar, fare serbestken kaleme döner, çizerken bitirir.
pub fn dugmele() {
    corseus_ortak::win::one_izin();
    yolla(DUGMELE);
}
impl Tahta {
    pub fn kur(ayar: TahtaAyar, haber: impl Fn(Olay) -> bool + Send + Sync + 'static) -> Self {
        let ayar = Arc::new(Mutex::new(ayar));
        let (a, haber): (_, Haber) = (ayar.clone(), Arc::new(haber));
        let (g, al) = std::sync::mpsc::channel();
        let is = std::thread::spawn(move || calis(a, haber, g));
        let _ = al.recv();
        Tahta { ayar, is: Some(is) }
    }
    pub fn ayarla(&self, a: TahtaAyar) {
        *self.ayar.lock().unwrap() = a;
        yolla(AYARLA);
    }
}
impl Drop for Tahta {
    fn drop(&mut self) {
        yolla(CIK);
        if let Some(i) = self.is.take() {
            let _ = i.join();
        }
    }
}

/// Doğrudan yazılan BGRA pencere yüzeyi.
struct Yuzey {
    p: HWND,
    dc: HDC,
    bmp: HBITMAP,
    eski: HGDIOBJ,
    bit: *mut u8,
    en: i32,
    boy: i32,
}
impl Yuzey {
    fn yeni(p: HWND, en: i32, boy: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut b: BITMAPINFO = std::mem::zeroed();
            b.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: en, biHeight: -boy, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bit = null_mut();
            let bmp = CreateDIBSection(dc, &b, DIB_RGB_COLORS, &mut bit, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            let eski = SelectObject(dc, bmp);
            Some(Yuzey { p, dc, bmp, eski, bit: bit.cast(), en, boy })
        }
    }
    fn dilim(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bit, (self.en * self.boy * 4) as usize) }
    }
    fn goster(&self, yer: Option<(i32, i32)>, a: Alan, opak: bool) {
        unsafe {
            let y = yer.map(|(x, y)| POINT { x, y });
            let boy = SIZE { cx: self.en, cy: self.boy };
            let k = RECT { left: a.0, top: a.1, right: a.2, bottom: a.3 };
            let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: if opak { 0 } else { AC_SRC_ALPHA as u8 } };
            let i = UPDATELAYEREDWINDOWINFO {
                cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: null_mut(),
                pptDst: y.as_ref().map_or(null(), |y| y),
                psize: &boy,
                hdcSrc: self.dc,
                pptSrc: &POINT { x: 0, y: 0 },
                crKey: 0,
                pblend: &b,
                dwFlags: ULW_ALPHA,
                prcDirty: &k,
            };
            UpdateLayeredWindowIndirect(self.p, &i);
        }
    }
    fn tam(&self) -> Alan {
        Alan(0, 0, self.en, self.boy)
    }
}
impl Drop for Yuzey {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.eski);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct Buyutec {
    /// Büyütmeden önceki ekranın dondurulmuş hâli.
    foto: Yuzey,
    kat: f32,
    sabit: bool,
    eski: Vec<Rc<Cizgi>>,
    eski_gecmis: (Vec<Vec<Rc<Cizgi>>>, Vec<Vec<Rc<Cizgi>>>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dugme {
    Tut,
    Renk(usize),
    Kalin(usize),
    Arac(Arac),
    Geri,
    Temizle,
    Resim,
    Fare,
    Bitir,
}

struct Oturum {
    x: i32,
    y: i32,
    o: f32,
    tahta: Yuzey,
    panel: Yuzey,
    taban: Vec<u8>,
    zemin: Option<Vec<u8>>,
    l: Vec<Rc<Cizgi>>,
    geri: Vec<Vec<Rc<Cizgi>>>,
    ileri: Vec<Vec<Rc<Cizgi>>>,
    canli: Option<Cizgi>,
    siliyor: bool,
    arac: Arac,
    onceki_arac: Arac,
    fare: bool,
    buyutec: Option<Buyutec>,
    ustunde: Option<Dugme>,
    haber: Option<String>,
    tasi: Option<i32>,
    yazi: FontVec,
    onceki: HWND,
    son: (f32, f32),
}

struct Merkez {
    ayar: Arc<Mutex<TahtaAyar>>,
    haber: Haber,
    a: TahtaAyar,
    o: Option<Oturum>,
}

thread_local!(static M: RefCell<Option<Merkez>> = const { RefCell::new(None) });

const PAY: f32 = 176.0;
const EN: f32 = 104.0;
const BOY: f32 = 536.0;

fn yerlesim() -> Vec<(Dugme, [f32; 4])> {
    let mut v = vec![(Dugme::Tut, [PAY, 0.0, EN, 22.0])];
    for i in 0..5 {
        v.push((Dugme::Renk(i), [PAY, 23.0 + i as f32 * 33.0, EN, 32.0]));
    }
    for i in 0..3 {
        v.push((Dugme::Kalin(i), [PAY + 4.0 + i as f32 * 32.0, 192.0, 32.0, 34.0]));
    }
    let a = [Dugme::Arac(Arac::Kalem), Dugme::Arac(Arac::Fosfor), Dugme::Arac(Arac::Ok), Dugme::Arac(Arac::Kutu), Dugme::Arac(Arac::Daire), Dugme::Arac(Arac::Yazi), Dugme::Arac(Arac::Silgi), Dugme::Arac(Arac::Buyut), Dugme::Geri, Dugme::Temizle, Dugme::Resim, Dugme::Fare];
    for (i, d) in a.into_iter().enumerate() {
        v.push((d, [PAY + 7.0 + (i % 2) as f32 * 46.0, 232.0 + (i / 2) as f32 * 41.0 + if i > 7 { 6.0 } else { 0.0 }, 44.0, 39.0]));
    }
    v.push((Dugme::Bitir, [PAY + 7.0, 490.0, 90.0, 36.0]));
    v
}
fn adi(d: Dugme) -> &'static str {
    match d {
        Dugme::Tut => iki("Tutup taşı", "Drag to move"),
        Dugme::Renk(_) => "",
        Dugme::Kalin(i) => [iki("İnce", "Thin"), iki("Orta", "Medium"), iki("Kalın", "Thick")][i],
        Dugme::Arac(a) => match a {
            Arac::Kalem => iki("Kalem", "Pen"),
            Arac::Fosfor => iki("Fosforlu kalem", "Highlighter"),
            Arac::Ok => iki("Ok", "Arrow"),
            Arac::Kutu => iki("Kutu", "Box"),
            Arac::Daire => iki("Daire", "Circle"),
            Arac::Yazi => iki("Yazı", "Text"),
            Arac::Silgi => iki("Silgi", "Eraser"),
            Arac::Buyut => iki("Büyüt", "Zoom"),
        },
        Dugme::Geri => iki("Geri al", "Undo"),
        Dugme::Temizle => iki("Hepsini sil", "Clear all"),
        Dugme::Resim => iki("Resmini kaydet", "Save a picture"),
        Dugme::Fare => iki("Fareyi bırak", "Use the mouse"),
        Dugme::Bitir => iki("Bitir (Esc)", "Finish (Esc)"),
    }
}

fn simge(d: Dugme, p: &mut PixmapMut, r: [f32; 4], o: f32, f: &FontVec) {
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let t = Transform::from_translate(x, y).post_scale(o, o);
    let (b, k) = (boya(0x2A2418, 255), kalem(2.4));
    let mut n = PathBuilder::new();
    let mut dolu = false;
    match d {
        Dugme::Arac(Arac::Kalem) => {
            n.move_to(-10.0, 5.0);
            n.cubic_to(-6.0, -12.0, -1.0, -6.0, -2.0, 1.0);
            n.cubic_to(-3.0, 9.0, 4.0, 9.0, 10.0, -5.0);
        }
        Dugme::Arac(Arac::Fosfor) => {
            n.move_to(-9.0, 0.0);
            n.line_to(9.0, 0.0);
            p.stroke_path(&n.finish().unwrap(), &boya(0x2A2418, 90), &kalem(10.0), t, None);
            n = PathBuilder::new();
            n.move_to(-10.0, 9.0);
            n.line_to(10.0, 9.0);
        }
        Dugme::Arac(Arac::Ok) => {
            n.move_to(-9.0, 8.0);
            n.line_to(9.0, -8.0);
            n.move_to(0.0, -8.5);
            n.line_to(9.0, -8.0);
            n.line_to(8.5, 1.0);
        }
        Dugme::Arac(Arac::Kutu) => n.push_path(&yuvarlak(-10.0, -7.5, 20.0, 15.0, [2.5; 4])),
        Dugme::Arac(Arac::Daire) => n.push_oval(tiny_skia::Rect::from_xywh(-10.5, -8.0, 21.0, 16.0).unwrap()),
        Dugme::Arac(Arac::Yazi) => {
            if let Some(h) = metin_yolu(f, "A", 23.0, -7.7, -18.0) {
                p.fill_path(&h, &b, FillRule::Winding, t, None);
            }
            return;
        }
        Dugme::Arac(Arac::Silgi) => {
            n.move_to(-9.0, 2.0);
            n.line_to(1.0, -8.0);
            n.line_to(9.0, 0.0);
            n.line_to(1.0, 8.0);
            n.line_to(-3.0, 8.0);
            n.close();
            n.move_to(-4.0, -3.0);
            n.line_to(4.0, 5.0);
        }
        Dugme::Arac(Arac::Buyut) => {
            n.push_circle(-2.0, -2.0, 7.0);
            n.move_to(3.4, 3.4);
            n.line_to(9.0, 9.0);
            n.move_to(-5.0, -2.0);
            n.line_to(1.0, -2.0);
            n.move_to(-2.0, -5.0);
            n.line_to(-2.0, 1.0);
        }
        Dugme::Geri => {
            n.move_to(-4.0, -9.0);
            n.line_to(-9.0, -4.0);
            n.line_to(-4.0, 1.0);
            n.move_to(-9.0, -4.0);
            n.line_to(3.0, -4.0);
            n.cubic_to(11.0, -4.0, 11.0, 7.0, 3.0, 7.0);
            n.line_to(-3.0, 7.0);
        }
        Dugme::Temizle => {
            n.move_to(-9.0, -6.0);
            n.line_to(9.0, -6.0);
            n.move_to(-3.0, -9.5);
            n.line_to(3.0, -9.5);
            n.move_to(-7.0, -6.0);
            n.line_to(-5.5, 9.0);
            n.line_to(5.5, 9.0);
            n.line_to(7.0, -6.0);
        }
        Dugme::Resim => {
            n.push_path(&yuvarlak(-10.5, -6.0, 21.0, 14.5, [3.0; 4]));
            n.move_to(-4.0, -6.0);
            n.line_to(-2.0, -9.5);
            n.line_to(2.0, -9.5);
            n.line_to(4.0, -6.0);
            n.push_circle(0.0, 1.0, 3.6);
        }
        Dugme::Fare => {
            n.move_to(-6.0, -10.0);
            n.line_to(-6.0, 7.0);
            n.line_to(-2.0, 3.5);
            n.line_to(1.0, 9.5);
            n.line_to(4.0, 8.0);
            n.line_to(1.2, 2.3);
            n.line_to(6.5, 2.0);
            n.close();
            dolu = true;
        }
        _ => return,
    }
    if let Some(n) = n.finish() {
        if dolu {
            p.fill_path(&n, &b, FillRule::Winding, t, None);
        } else {
            p.stroke_path(&n, &b, &k, t, None);
        }
    }
}

fn pencere(sinif: &str, sahip: HWND, ek: u32) -> HWND {
    unsafe {
        let s = genis(sinif);
        CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | ek, s.as_ptr(), genis(iki("Ekran Kalemi", "Screen Pen")).as_ptr(), WS_POPUP, 0, 0, 1, 1, sahip, null_mut(), GetModuleHandleW(null()), null())
    }
}
fn basili(t: u16) -> bool {
    unsafe { GetKeyState(t as i32) < 0 }
}

impl Oturum {
    fn ac(a: &TahtaAyar) -> Option<Self> {
        unsafe {
            let mut f = POINT { x: 0, y: 0 };
            GetCursorPos(&mut f);
            let mut b: MONITORINFO = std::mem::zeroed();
            b.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromPoint(f, MONITOR_DEFAULTTONEAREST), &mut b);
            let r = b.rcMonitor;
            let (en, boy) = (r.right - r.left, r.bottom - r.top);
            let yazi = ["seguisb.ttf", "segoeui.ttf", "arialbd.ttf"].iter().find_map(|y| FontVec::try_from_vec(std::fs::read(std::path::Path::new(&std::env::var_os("SystemRoot")?).join("Fonts").join(y)).ok()?).ok())?;
            let onceki = GetForegroundWindow();
            let p = pencere("EkranKalemiTahta", null_mut(), 0);
            let s = pencere("EkranKalemiPanel", p, WS_EX_NOACTIVATE);
            SetWindowPos(p, null_mut(), r.left, r.top, en, boy, SWP_NOACTIVATE | SWP_NOZORDER);
            let o = (GetDpiForWindow(p) as f32 / 96.0).min(boy as f32 * 0.96 / BOY);
            let tahta = Yuzey::yeni(p, en, boy);
            let panel = Yuzey::yeni(s, ((PAY + EN) * o).ceil() as i32, (BOY * o).ceil() as i32);
            let (Some(tahta), Some(panel)) = (tahta, panel) else {
                DestroyWindow(s);
                DestroyWindow(p);
                return None;
            };
            let mut t = Oturum {
                x: r.left,
                y: r.top,
                o,
                taban: vec![0; (en * boy * 4) as usize],
                tahta,
                panel,
                zemin: None,
                l: vec![],
                geri: vec![],
                ileri: vec![],
                canli: None,
                siliyor: false,
                arac: Arac::Kalem,
                onceki_arac: Arac::Kalem,
                fare: false,
                buyutec: None,
                ustunde: None,
                haber: None,
                tasi: None,
                yazi,
                onceki,
                son: ((f.x - r.left) as f32, (f.y - r.top) as f32),
            };
            t.hepsi(true);
            t.panel_ciz(a);
            ShowWindow(p, SW_SHOWNOACTIVATE);
            ShowWindow(s, SW_SHOWNOACTIVATE);
            SetForegroundWindow(p);
            Some(t)
        }
    }
    fn kapat(self, eskiye: bool) {
        unsafe {
            let (p, s) = (self.tahta.p, self.panel.p);
            let onceki = self.onceki;
            drop(self);
            DestroyWindow(s);
            DestroyWindow(p);
            if eskiye {
                SetForegroundWindow(onceki);
            }
        }
    }

    // ---- tahta
    /// Bitmiş çizimleri bu alanda yeniden kurar.
    fn tabanla(&mut self, a: Alan) {
        let Some(a) = a.icinde(self.tahta.en, self.tahta.boy) else { return };
        let (w, h, en) = ((a.2 - a.0) as usize, (a.3 - a.1) as usize, self.tahta.en as usize);
        let mut b = vec![0u8; w * h * 4];
        for (i, s) in b.chunks_exact_mut(w * 4).enumerate() {
            let bas = ((a.1 as usize + i) * en + a.0 as usize) * 4;
            match &self.zemin {
                Some(z) => s.copy_from_slice(&z[bas..bas + w * 4]),
                // Tam saydam yer fareyi geçirir; gözle görülmeyen en ince katman tutar.
                None => s.chunks_exact_mut(4).for_each(|p| p[3] = 1),
            }
        }
        if let Some(mut p) = PixmapMut::from_bytes(&mut b, w as u32, h as u32) {
            for c in &self.l {
                if c.alan(&self.yazi).kesisir(a) {
                    c.ciz(&mut p, a.0 as f32, a.1 as f32, &self.yazi, false);
                }
            }
        }
        for (i, s) in b.chunks_exact(w * 4).enumerate() {
            let bas = ((a.1 as usize + i) * en + a.0 as usize) * 4;
            self.taban[bas..bas + w * 4].copy_from_slice(s);
        }
    }
    /// Taban + canlı çizim, ekrana.
    fn yansit(&mut self, a: Alan) {
        let Some(a) = a.icinde(self.tahta.en, self.tahta.boy) else { return };
        let (w, h, en) = ((a.2 - a.0) as usize, (a.3 - a.1) as usize, self.tahta.en as usize);
        let mut b = Vec::with_capacity(w * h * 4);
        for i in 0..h {
            let bas = ((a.1 as usize + i) * en + a.0 as usize) * 4;
            b.extend_from_slice(&self.taban[bas..bas + w * 4]);
        }
        if let (Some(c), Some(mut p)) = (&self.canli, PixmapMut::from_bytes(&mut b, w as u32, h as u32)) {
            c.ciz(&mut p, a.0 as f32, a.1 as f32, &self.yazi, true);
        }
        let t = self.tahta.dilim();
        for (i, s) in b.chunks_exact(w * 4).enumerate() {
            let bas = ((a.1 as usize + i) * en + a.0 as usize) * 4;
            t[bas..bas + w * 4].copy_from_slice(s);
        }
        self.tahta.goster(None, a, false);
    }
    fn hepsi(&mut self, yerlestir: bool) {
        self.tabanla(self.tahta.tam());
        if yerlestir {
            let t = Alan(0, 0, self.tahta.en, self.tahta.boy);
            let (dst, src) = (self.tahta.bit, self.taban.as_ptr());
            unsafe { std::ptr::copy_nonoverlapping(src, dst, self.taban.len()) };
            self.tahta.goster(Some((self.x, self.y)), t, false);
        } else {
            self.yansit(self.tahta.tam());
        }
    }
    fn hatirla(&mut self) {
        self.geri.push(self.l.clone());
        if self.geri.len() > 200 {
            self.geri.remove(0);
        }
        self.ileri.clear();
    }
    /// Canlı çizimi kalıcı yapar.
    fn isle(&mut self) {
        let Some(c) = self.canli.take() else { return };
        let a = c.alan(&self.yazi);
        let bos = match c.arac {
            Arac::Yazi => c.metin.trim().is_empty(),
            Arac::Kalem | Arac::Fosfor => false,
            _ => c.n.windows(2).all(|n| (n[0].0 - n[1].0).hypot(n[0].1 - n[1].1) < 3.0),
        };
        if !bos {
            self.hatirla();
            self.l.push(Rc::new(c));
            self.tabanla(a);
        }
        self.yansit(a);
    }
    fn geri_al(&mut self, ileri: bool) {
        self.isle();
        let v = if ileri { self.ileri.pop() } else { self.geri.pop() };
        if let Some(v) = v {
            let eski = std::mem::replace(&mut self.l, v);
            if ileri { &mut self.geri } else { &mut self.ileri }.push(eski);
            self.hepsi(false);
        }
    }
    fn temizle(&mut self) {
        self.canli = None;
        if !self.l.is_empty() {
            self.hatirla();
            self.l.clear();
        }
        self.hepsi(false);
    }
    fn sil(&mut self, p: (f32, f32)) {
        let f = &self.yazi;
        let Some(i) = self.l.iter().rposition(|c| c.degdi(p, f)) else { return };
        // Tek sürüklemede silinenler tek "geri al" olur.
        if !std::mem::replace(&mut self.siliyor, true) {
            self.hatirla();
        }
        let a = self.l.remove(i).alan(&self.yazi);
        self.tabanla(a);
        self.yansit(a);
    }
    fn bas(&mut self, p: (f32, f32), a: &TahtaAyar) {
        self.son = p;
        self.isle();
        match self.arac {
            Arac::Buyut => {
                if let Some(b) = &mut self.buyutec {
                    b.sabit = true;
                    let t = self.tahta.dilim();
                    t.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                    self.zemin = Some(t.to_vec());
                    self.arac = self.onceki_arac;
                    self.hepsi(false);
                    self.panel_ciz(a);
                }
            }
            Arac::Silgi => {
                self.siliyor = false;
                unsafe { SetCapture(self.tahta.p) };
                self.sil(p);
            }
            t => {
                let mut c = Cizgi { arac: t, renk: a.kalemler[a.renk], kalin: KALINLIK[a.kalin] * self.o * if t == Arac::Fosfor { 3.2 } else { 1.0 }, n: vec![p], metin: String::new() };
                if t == Arac::Yazi {
                    c.n[0].1 -= c.yazi_boyu() * 0.7;
                } else {
                    unsafe { SetCapture(self.tahta.p) };
                }
                let r = c.alan(&self.yazi);
                self.canli = Some(c);
                self.yansit(r);
            }
        }
    }
    fn oynat(&mut self, mut p: (f32, f32), basili_: bool) {
        self.son = p;
        if self.arac == Arac::Buyut {
            self.buyut_goster();
            return;
        }
        if !basili_ {
            return;
        }
        if self.arac == Arac::Silgi {
            self.sil(p);
            return;
        }
        let Some(c) = &mut self.canli else { return };
        if c.arac == Arac::Yazi {
            return;
        }
        let shift = basili(VK_SHIFT);
        let eski = c.alan(&self.yazi);
        let serbest = matches!(c.arac, Arac::Kalem | Arac::Fosfor);
        let b = c.n[0];
        let r = if serbest && !shift {
            let s = *c.n.last().unwrap();
            if (s.0 - p.0).hypot(s.1 - p.1) < 1.5 {
                return;
            }
            c.n.push(p);
            c.alan_son(c.n.len().saturating_sub(4), &self.yazi)
        } else {
            let (mut dx, mut dy) = (p.0 - b.0, p.1 - b.1);
            if shift && matches!(c.arac, Arac::Kutu | Arac::Daire) {
                let k = dx.abs().max(dy.abs());
                (dx, dy) = (k.copysign(dx), k.copysign(dy));
            } else if shift {
                // 15 derecelik adımlar: düz çizgi kolay tutulur.
                let (u, aci) = (dx.hypot(dy), (dy.atan2(dx) / 15f32.to_radians()).round() * 15f32.to_radians());
                (dx, dy) = (u * aci.cos(), u * aci.sin());
            }
            p = (b.0 + dx, b.1 + dy);
            c.n = vec![b, p];
            eski.birlesik(c.alan(&self.yazi))
        };
        self.yansit(r);
    }
    fn harf(&mut self, c: char) {
        let Some(m) = self.canli.as_mut().filter(|c| c.arac == Arac::Yazi) else { return };
        let eski = m.alan(&self.yazi);
        match c {
            '\u{8}' => drop(m.metin.pop()),
            '\r' => m.metin.push('\n'),
            c if !c.is_control() && m.metin.chars().count() < 500 => m.metin.push(c),
            _ => return,
        }
        let r = eski.birlesik(m.alan(&self.yazi));
        self.yansit(r);
    }

    // ---- büyüteç
    /// Kalemlik görünmeden ekranın şu anki hâli.
    fn fotograf(&mut self) -> Option<Yuzey> {
        unsafe {
            ShowWindow(self.panel.p, SW_HIDE);
            DwmFlush();
            DwmFlush();
            let y = Yuzey::yeni(null_mut(), self.tahta.en, self.tahta.boy)?;
            let e = GetDC(null_mut());
            BitBlt(y.dc, 0, 0, y.en, y.boy, e, self.x, self.y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(null_mut(), e);
            GdiFlush();
            ShowWindow(self.panel.p, SW_SHOWNOACTIVATE);
            Some(y)
        }
    }
    fn buyut_ac(&mut self) {
        self.isle();
        self.buyut_kapat();
        let Some(foto) = self.fotograf() else { return };
        self.onceki_arac = if matches!(self.arac, Arac::Buyut | Arac::Silgi) { Arac::Kalem } else { self.arac };
        self.arac = Arac::Buyut;
        self.buyutec = Some(Buyutec { foto, kat: 2.0, sabit: false, eski: std::mem::take(&mut self.l), eski_gecmis: (std::mem::take(&mut self.geri), std::mem::take(&mut self.ileri)) });
        self.buyut_goster();
    }
    fn buyut_goster(&mut self) {
        let Some(b) = self.buyutec.as_ref().filter(|b| !b.sabit) else { return };
        let (en, boy) = (self.tahta.en, self.tahta.boy);
        let (w, h) = ((en as f32 / b.kat).round() as i32, (boy as f32 / b.kat).round() as i32);
        // İmlecin altındaki yer imlecin altında kalır.
        let (x, y) = ((self.son.0 - self.son.0 / b.kat).round() as i32, (self.son.1 - self.son.1 / b.kat).round() as i32);
        unsafe {
            SetStretchBltMode(self.tahta.dc, if b.kat.fract() == 0.0 && b.kat > 3.0 { COLORONCOLOR } else { HALFTONE });
            SetBrushOrgEx(self.tahta.dc, 0, 0, null_mut());
            StretchBlt(self.tahta.dc, 0, 0, en, boy, b.foto.dc, x.clamp(0, en - w), y.clamp(0, boy - h), w, h, SRCCOPY);
            GdiFlush();
        }
        self.tahta.goster(None, self.tahta.tam(), true);
    }
    fn buyut_kapat(&mut self) -> bool {
        let Some(b) = self.buyutec.take() else { return false };
        self.canli = None;
        self.zemin = None;
        self.l = b.eski;
        (self.geri, self.ileri) = b.eski_gecmis;
        if self.arac == Arac::Buyut {
            self.arac = self.onceki_arac;
        }
        self.hepsi(false);
        true
    }
    fn fare_birak(&mut self, v: bool) {
        self.isle();
        if v {
            self.buyut_kapat();
        }
        self.fare = v;
        unsafe {
            let s = GetWindowLongPtrW(self.tahta.p, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT as isize;
            SetWindowLongPtrW(self.tahta.p, GWL_EXSTYLE, if v { s | t } else { s & !t });
            SetForegroundWindow(if v { self.onceki } else { self.tahta.p });
        }
    }

    // ---- kalemlik
    fn ayna(&self, sol: bool, r: [f32; 4]) -> [f32; 4] {
        let x = if sol { PAY + EN - r[0] - r[2] } else { r[0] };
        [x * self.o, r[1] * self.o, r[2] * self.o, r[3] * self.o]
    }
    /// Düğmeler solda da aynı sırada kalır; yalnız kenara bağlı parçalar ters döner.
    fn kay(&self, sol: bool, r: [f32; 4]) -> [f32; 4] {
        let x = if sol { r[0] - PAY } else { r[0] };
        [x * self.o, r[1] * self.o, r[2] * self.o, r[3] * self.o]
    }
    fn panel_ciz(&mut self, a: &TahtaAyar) {
        let (o, sol) = (self.o, a.sol);
        let (en, boy) = (self.panel.en, self.panel.boy);
        let mut b = vec![0u8; (en * boy * 4) as usize];
        let mut p = PixmapMut::from_bytes(&mut b, en as u32, boy as u32).unwrap();
        let t = Transform::identity();
        let kutu = |p: &mut PixmapMut, r: [f32; 4], k: f32, tek: bool, renk: u32, alfa: u8| {
            let k = k * o;
            let q = if !tek { [k; 4] } else if sol { [0.0, k, k, 0.0] } else { [k, 0.0, 0.0, k] };
            p.fill_path(&yuvarlak(r[0], r[1], r[2], r[3], q), &boya(renk, alfa), FillRule::Winding, t, None);
        };
        // İnce gölge ve gövde
        kutu(&mut p, self.ayna(sol, [PAY - 2.0, 0.0, EN + 2.0, BOY]), 18.0, true, 0x3A2A00, 70);
        kutu(&mut p, self.ayna(sol, [PAY, 1.0, EN, BOY - 3.0]), 17.0, true, 0xF5C542, 255);
        for i in 0..3 {
            kutu(&mut p, self.ayna(sol, [PAY + 38.0 + i as f32 * 11.0, 9.0, 5.0, 5.0]), 2.5, false, 0x9A7410, 255);
        }
        for (d, r) in yerlesim() {
            let ust = self.ustunde == Some(d);
            match d {
                Dugme::Tut => {}
                Dugme::Renk(i) => {
                    let x = if i == a.renk { PAY - 18.0 } else if ust { PAY + 6.0 } else { PAY + 16.0 };
                    let g = [x, r[1] + 3.0, PAY + EN - x, 26.0];
                    let k = self.ayna(sol, g);
                    kutu(&mut p, self.ayna(sol, [x, r[1] + 5.0, PAY + EN - x, 26.0]), 13.0, true, 0x3A2A00, 50);
                    kutu(&mut p, k, 13.0, true, a.kalemler[i], 255);
                    // Kapağın ucu ile gövdeyi ayıran açık çizgi
                    kutu(&mut p, self.ayna(sol, [x + 30.0, r[1] + 3.0, 4.0, 26.0]), 0.0, false, 0xFFFFFF, 130);
                }
                Dugme::Kalin(i) => {
                    if a.kalin == i || ust {
                        kutu(&mut p, self.kay(sol, r), 9.0, false, 0xFFF6D6, if a.kalin == i { 255 } else { 120 });
                    }
                    let c = [2.5, 4.5, 7.5][i];
                    kutu(&mut p, self.kay(sol, [r[0] + 16.0 - c, r[1] + 17.0 - c, c * 2.0, c * 2.0]), c, false, 0x2A2418, 255);
                }
                Dugme::Bitir => {
                    let k = self.kay(sol, r);
                    kutu(&mut p, k, 10.0, false, if ust { 0x4A3F2A } else { 0x2A2418 }, 255);
                    let m = iki("Bitir", "Finish");
                    let e = metin_olc(&self.yazi, m, 15.0 * o).0;
                    if let Some(y) = metin_yolu(&self.yazi, m, 15.0 * o, k[0] + (k[2] - e) / 2.0, k[1] + 7.0 * o) {
                        p.fill_path(&y, &boya(0xFFFFFF, 255), FillRule::Winding, t, None);
                    }
                }
                _ => {
                    let sec = match d {
                        Dugme::Arac(x) => !self.fare && (x == self.arac || x == Arac::Buyut && self.buyutec.is_some()),
                        Dugme::Fare => self.fare,
                        _ => false,
                    };
                    let k = self.kay(sol, r);
                    if sec || ust {
                        kutu(&mut p, k, 10.0, false, 0xFFFDF5, if sec { 255 } else { 120 });
                    }
                    simge(d, &mut p, k, o, &self.yazi);
                }
            }
        }
        // Yanındaki ad balonu
        let (m, y) = match (&self.haber, self.ustunde) {
            (Some(h), _) => (h.clone(), 438.0 + 26.0),
            (None, Some(d)) if !adi(d).is_empty() => (adi(d).to_string(), yerlesim().iter().find(|x| x.0 == d).map_or(0.0, |x| x.1[1] + x.1[3] / 2.0)),
            _ => (String::new(), 0.0),
        };
        if !m.is_empty() {
            let e = metin_olc(&self.yazi, &m, 14.0).0;
            let k = self.ayna(sol, [PAY - 28.0 - e, (y - 15.0).max(2.0), e + 20.0, 30.0]);
            kutu(&mut p, k, 9.0, false, 0x2A2418, 240);
            if let Some(y) = metin_yolu(&self.yazi, &m, 14.0 * o, k[0] + 10.0 * o, k[1] + 5.0 * o) {
                p.fill_path(&y, &boya(0xFFFFFF, 255), FillRule::Winding, t, None);
            }
        }
        self.panel.dilim().copy_from_slice(&b);
        let yer = (if sol { self.x } else { self.x + self.tahta.en - en }, self.y + ((self.tahta.boy - boy) as f32 * a.yer.clamp(0.0, 1.0)) as i32);
        self.panel.goster(Some(yer), Alan(0, 0, en, boy), false);
    }
    fn bul(&self, sol: bool, x: f32, y: f32) -> Option<Dugme> {
        yerlesim().into_iter().find(|(d, r)| {
            let r = if matches!(d, Dugme::Renk(_)) { self.ayna(sol, *r) } else { self.kay(sol, *r) };
            x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
        }).map(|x| x.0)
    }
}

impl Merkez {
    fn kaydet(&mut self) {
        *self.ayar.lock().unwrap() = self.a.clone();
        (self.haber)(Olay::Ayar(self.a.clone()));
    }
    fn bitir(&mut self) {
        if let Some(o) = self.o.take() {
            // Sıra önemli: başka programa geçtikten sonra Windows kendi penceremizi öne aldırmaz.
            let geldi = (self.haber)(Olay::Bitti);
            o.kapat(!geldi);
        }
    }
    fn sec(&mut self, d: Dugme) {
        let Some(o) = &mut self.o else { return };
        let mut kayit = false;
        match d {
            Dugme::Tut => return,
            Dugme::Renk(i) | Dugme::Kalin(i) => {
                if matches!(d, Dugme::Renk(_)) {
                    self.a.renk = i;
                } else {
                    self.a.kalin = i;
                }
                if o.arac == Arac::Silgi {
                    o.arac = Arac::Kalem;
                }
                kayit = true;
                if o.fare {
                    o.fare_birak(false);
                }
                // Yazarken renk ve boy yazıya hemen işler.
                if let Some(c) = o.canli.as_mut().filter(|c| c.arac == Arac::Yazi) {
                    let e = c.alan(&o.yazi);
                    c.renk = self.a.kalemler[self.a.renk];
                    c.kalin = KALINLIK[self.a.kalin] * o.o;
                    let e = e.birlesik(c.alan(&o.yazi));
                    o.yansit(e);
                }
            }
            Dugme::Arac(a) => {
                if o.fare {
                    o.fare_birak(false);
                }
                if a == Arac::Buyut {
                    if !o.buyut_kapat() {
                        o.buyut_ac();
                    }
                } else {
                    o.isle();
                    if o.buyutec.as_ref().is_some_and(|b| !b.sabit) {
                        o.buyut_kapat();
                    }
                    o.arac = a;
                }
            }
            Dugme::Geri => o.geri_al(false),
            Dugme::Temizle => o.temizle(),
            Dugme::Fare => {
                let v = !o.fare;
                o.fare_birak(v);
            }
            Dugme::Resim => {
                o.isle();
                if let Some(f) = o.fotograf() {
                    self.resimle(f);
                }
            }
            Dugme::Bitir => return self.bitir(),
        }
        if let Some(o) = &mut self.o {
            o.panel_ciz(&self.a);
        }
        if kayit {
            self.kaydet();
        }
    }
    /// Panoya kopyalar, dosyaya arka planda yazar.
    fn resimle(&mut self, mut f: Yuzey) {
        let (en, boy) = (f.en, f.boy);
        let b = f.dilim();
        b.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let mut v = b.to_vec();
        drop(f);
        unsafe {
            if OpenClipboard(MERKEZ.load(SeqCst) as HWND) != 0 {
                EmptyClipboard();
                let bas = BITMAPINFOHEADER { biSize: 40, biWidth: en, biHeight: boy, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
                let h = GlobalAlloc(GMEM_MOVEABLE, 40 + v.len());
                let g = GlobalLock(h) as *mut u8;
                if !g.is_null() {
                    std::ptr::copy_nonoverlapping((&bas as *const BITMAPINFOHEADER).cast(), g, 40);
                    let s = en as usize * 4;
                    for (i, r) in v.chunks_exact(s).rev().enumerate() {
                        std::ptr::copy_nonoverlapping(r.as_ptr(), g.add(40 + i * s), s);
                    }
                    GlobalUnlock(h);
                    if SetClipboardData(8, h).is_null() {
                        GlobalFree(h);
                    }
                }
                CloseClipboard();
            }
        }
        let (haber, klasor) = (self.haber.clone(), self.a.klasor.clone().unwrap_or_else(resim_klasoru));
        std::thread::spawn(move || {
            v.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            let ad = corseus_ortak::chrono::Local::now().format("%Y-%m-%d %H.%M.%S.png").to_string();
            let yol = klasor.join(format!("{} {ad}", iki("Ekran", "Screen")));
            let tamam = std::fs::create_dir_all(&klasor).is_ok() && corseus_ortak::image::save_buffer(&yol, &v, en as u32, boy as u32, corseus_ortak::image::ColorType::Rgba8).is_ok();
            haber(Olay::Resim(tamam.then_some(yol)));
            unsafe { PostMessageW(MERKEZ.load(SeqCst) as HWND, RESIM_BITTI, tamam as usize, 0) };
        });
    }
    /// Tahta ve kalemlik mesajları. `None`: Windows'un kendi davranışı.
    fn mesaj(&mut self, h: HWND, m: u32, w: usize, l: isize) -> Option<isize> {
        let (px, py) = ((l & 0xFFFF) as i16 as f32, ((l >> 16) & 0xFFFF) as i16 as f32);
        match m {
            DUGMELE => {
                match &mut self.o {
                    None => {
                        self.a = self.ayar.lock().unwrap().clone();
                        self.o = Oturum::ac(&self.a);
                        if self.o.is_none() {
                            (self.haber)(Olay::Bitti);
                        }
                    }
                    Some(o) if o.fare => {
                        o.fare_birak(false);
                        o.panel_ciz(&self.a);
                    }
                    Some(_) => self.bitir(),
                }
                return Some(0);
            }
            BITIR => {
                self.bitir();
                return Some(0);
            }
            AYARLA => {
                self.a = self.ayar.lock().unwrap().clone();
                if let Some(o) = &mut self.o {
                    o.panel_ciz(&self.a);
                }
                return Some(0);
            }
            RESIM_BITTI => {
                if let Some(o) = &mut self.o {
                    o.haber = Some(if w == 1 { iki("Kaydedildi, kopyalandı", "Saved and copied") } else { iki("Kaydedilemedi", "Could not save") }.into());
                    o.panel_ciz(&self.a);
                    unsafe { SetTimer(o.panel.p, 1, 2200, None) };
                }
                return Some(0);
            }
            _ => {}
        }
        let o = self.o.as_mut()?;
        if h == o.panel.p {
            match m {
                WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as isize),
                WM_MOUSEMOVE => {
                    if o.tasi.is_some() {
                        let mut f = POINT { x: 0, y: 0 };
                        unsafe { GetCursorPos(&mut f) };
                        self.a.sol = f.x < o.x + o.tahta.en / 2;
                        self.a.yer = ((f.y - o.y) as f32 - 11.0 * o.o).max(0.0) / (o.tahta.boy - o.panel.boy).max(1) as f32;
                        self.a.yer = self.a.yer.min(1.0);
                        o.panel_ciz(&self.a);
                        return Some(0);
                    }
                    let y = o.bul(self.a.sol, px, py);
                    if y != o.ustunde {
                        o.ustunde = y;
                        o.panel_ciz(&self.a);
                        unsafe {
                            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                            TrackMouseEvent(&mut t);
                        }
                    }
                }
                WM_MOUSELEAVE_ => {
                    o.ustunde = None;
                    o.panel_ciz(&self.a);
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match o.bul(self.a.sol, px, py) {
                    Some(Dugme::Tut) => {
                        o.tasi = Some(0);
                        o.ustunde = None;
                        unsafe { SetCapture(h) };
                    }
                    Some(d) => self.sec(d),
                    None => {}
                },
                WM_LBUTTONUP => {
                    if o.tasi.take().is_some() {
                        unsafe { ReleaseCapture() };
                        self.kaydet();
                    }
                }
                WM_TIMER => {
                    unsafe { KillTimer(h, 1) };
                    o.haber = None;
                    o.panel_ciz(&self.a);
                }
                WM_SETCURSOR => {
                    unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
                    return Some(1);
                }
                _ => return None,
            }
            return Some(0);
        }
        if h != o.tahta.p {
            return None;
        }
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => o.bas((px, py), &self.a),
            WM_MOUSEMOVE => o.oynat((px, py), w & 1 != 0),
            WM_LBUTTONUP => {
                if o.canli.as_ref().is_some_and(|c| c.arac != Arac::Yazi) {
                    o.isle();
                }
                o.siliyor = false;
                unsafe { ReleaseCapture() };
            }
            WM_MOUSEWHEEL => {
                let yon = if (w >> 16) as i16 > 0 { 1 } else { -1 };
                if let Some(b) = o.buyutec.as_mut().filter(|b| !b.sabit) {
                    b.kat = (b.kat + yon as f32 * 0.5).clamp(1.5, 8.0);
                    o.buyut_goster();
                } else {
                    let k = (self.a.kalin as i32 + yon).clamp(0, 2) as usize;
                    if k != self.a.kalin {
                        self.sec(Dugme::Kalin(k));
                    }
                }
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(w as u32) {
                    if !basili(VK_CONTROL) || basili(VK_MENU) {
                        o.harf(c);
                    }
                }
            }
            WM_KEYDOWN => {
                let yaziyor = o.canli.as_ref().is_some_and(|c| c.arac == Arac::Yazi);
                match (w as u16, basili(VK_CONTROL)) {
                    (VK_ESCAPE, _) => {
                        if yaziyor {
                            o.isle();
                        } else if o.buyut_kapat() {
                            o.panel_ciz(&self.a);
                        } else {
                            self.bitir();
                        }
                    }
                    (VK_Z, true) => o.geri_al(basili(VK_SHIFT)),
                    (VK_Y, true) => o.geri_al(true),
                    (VK_S, true) => self.sec(Dugme::Resim),
                    (VK_DELETE, _) if !yaziyor => o.temizle(),
                    (t @ VK_1..=VK_5, false) if !yaziyor => self.sec(Dugme::Renk((t - VK_1) as usize)),
                    _ => return None,
                }
            }
            WM_SETCURSOR => {
                let c = if o.arac == Arac::Yazi { IDC_IBEAM } else if o.arac == Arac::Silgi { IDC_HAND } else { IDC_CROSS };
                unsafe { SetCursor(LoadCursorW(null_mut(), c)) };
                return Some(1);
            }
            WM_ERASEBKGND => return Some(1),
            _ => return None,
        }
        Some(0)
    }
}
const WM_MOUSELEAVE_: u32 = 0x02A3;

pub fn resim_klasoru() -> PathBuf {
    let r = corseus_ortak::dosya::kullanici_klasorleri();
    let k = std::env::var_os("CORSEUS_VERI").map(PathBuf::from).or_else(|| r.into_iter().find(|k| k.file_name().is_some_and(|a| a.eq_ignore_ascii_case("Pictures")))).unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures"));
    k.join(iki("Ekran Kalemi", "Screen Pen"))
}

unsafe extern "system" fn islev(h: HWND, m: u32, w: usize, l: isize) -> isize {
    // Kendi çağrılarımızdan dönen iç mesajlar (ödünç alınmışken) Windows'a bırakılır.
    let r = M.with(|x| x.try_borrow_mut().ok().and_then(|mut x| x.as_mut().and_then(|x| x.mesaj(h, m, w, l))));
    if m == CIK {
        M.with(|x| {
            if let Some(x) = x.borrow_mut().as_mut() {
                x.bitir()
            }
        });
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    r.unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) })
}

fn calis(ayar: Arc<Mutex<TahtaAyar>>, haber: Haber, hazir: std::sync::mpsc::Sender<()>) {
    unsafe {
        for ad in ["EkranKalemiTahta", "EkranKalemiPanel", "EkranKalemiMerkez"] {
            let ad = genis(ad);
            let mut s: WNDCLASSW = std::mem::zeroed();
            s.lpszClassName = ad.as_ptr();
            s.lpfnWndProc = Some(islev);
            s.hInstance = GetModuleHandleW(null());
            RegisterClassW(&s);
        }
        let a = ayar.lock().unwrap().clone();
        M.with(|x| *x.borrow_mut() = Some(Merkez { ayar, haber, a, o: None }));
        let h = CreateWindowExW(0, genis("EkranKalemiMerkez").as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), GetModuleHandleW(null()), null());
        MERKEZ.store(h as isize, SeqCst);
        let _ = hazir.send(());
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        M.with(|x| *x.borrow_mut() = None);
        DestroyWindow(h);
    }
}