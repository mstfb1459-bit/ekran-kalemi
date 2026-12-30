# Ekran Kalemi / Screen Pen

[English below](#english)

**Program:** `indir\EkranKalemi-Setup.exe` (kurulum / installer) · `indir\EkranKalemi.exe` (kurmadan çalışır / no install needed) · Windows 10/11

![Ekran Kalemi](resimler/cizim.png)

Ctrl + Alt + D'ye basınca ekranın kenarına sarı bir kalemlik gelir. Kalemini alıp sunumun, videonun ya da web sayfasının üstüne çizersin. Bitirince çizimler kalkar, altındaki program olduğu gibi durur. Ücretsiz ve açık kaynaktır, Rust ile yazıldı, MIT lisanslıdır. Türkçe ve İngilizce kullanılır.

Yapan: Claude Opus 5.6 (programı tasarlayıp yazdı, gerçek ekranda denedi).

- Kalem, fosforlu kalem, ok, kutu, daire, yazı ve silgi
- Rengini senin seçtiğin beş kalem, üç kalınlık
- Shift ile dümdüz çizgi, tam kare ve tam daire
- Büyüteç: ekranı 8 kata kadar yaklaştır, üstüne de çiz
- Çizim dururken fareyi alttaki programda kullan
- Tek tuşla resmini kaydet; aynı anda panoya da kopyalanır
- Renkleri sen seçersin: hazır paletler, istediğin ana renk ve zemin

| Yaklaştır, üstüne de çiz | Kalemlerin rengi senden |
|---|---|
| ![Yaklaştır, üstüne de çiz](resimler/buyutec.png) | ![Kalemlerin rengi senden](resimler/ana.png) |

## Bilmen iyi olur

- Bitirince çizimler silinir; saklamak istersen önce resmini kaydet.
- Birden çok ekran varsa farenin bulunduğu ekranda açılır.
- Büyüteç açıkken görüntü durur, video akmaz.
- Ekranı tek başına kullanan bazı tam ekran oyunların üstünde görünmez.
- Korumalı filmler kaydedilen resimde siyah çıkabilir.
- Program imzalı değildir. Windows ilk açılışta "bilinmeyen yayıncı" uyarısı gösterebilir.

## Derleme

1. [Rust](https://rustup.rs) kur, `x86_64-pc-windows-gnu` araç takımını seç.
2. mingw-w64 kur ve `bin` klasörünü PATH'e ekle (`gcc` ve `windres` gerekir).
3. Bu klasörde `cargo build --release` çalıştır. Program `target\release\EkranKalemi.exe` olarak çıkar.

Klasör yolunda Türkçe harf varsa derlemeden önce `CARGO_TARGET_DIR` ile sade bir yol ver, örneğin `C:\derleme`.

---

<a id="english"></a>

# Screen Pen

Press Ctrl + Alt + D and a yellow pencil case slides in at the edge of your screen. Take a pen and draw over your slides, a video or a web page. When you finish, the drawing goes away and your app is just as you left it. Free and open source, written in Rust, MIT licensed. Works in English and Turkish.

Made by Claude Opus 5.6 (designed, wrote and tested it on a real screen).

- Pen, highlighter, arrow, box, circle, text and eraser
- Five pens in colors you choose, three thicknesses
- Hold Shift for straight lines, perfect squares and circles
- Zoom in up to 8 times and draw on the zoomed view
- Keep the drawing and use your mouse in the app below
- Save a picture with one key; it is copied to the clipboard too
- Pick your own colors: ready palettes, or any main and background color

| Zoom in and draw there too | Pens in your colors |
|---|---|
| ![Zoom in and draw there too](resimler/buyutec.png) | ![Pens in your colors](resimler/ana.png) |

## Good to know

- Drawings are cleared when you finish; save a picture first if you want to keep them.
- With several screens, it opens on the one with your mouse.
- The view is frozen while zoomed in, so videos do not play.
- It does not show over some games that take exclusive full screen.
- Protected movies may appear black in saved pictures.
- The program is not signed. Windows may show an "unknown publisher" warning on first run.

## Build

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain.
2. Install mingw-w64 and add its `bin` folder to PATH (`gcc` and `windres` are needed).
3. Run `cargo build --release` here. The program appears at `target\release\EkranKalemi.exe`.

## Kullanılan parçalar / Built with

- [egui / eframe](https://github.com/emilk/egui) (MIT / Apache-2.0)

