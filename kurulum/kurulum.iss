; Ekran Kalemi kurulum programı: ISCC /DKaynak=<release klasörü> kurulum.iss
#define Ad "Ekran Kalemi"
#define Kimlik "8CFE5EA8-5294-5E58-A469-1B5C36772082"
#define Exe "EkranKalemi.exe"
#ifndef Kaynak
  #define Kaynak SourcePath + "..\target\release"
#endif
#define Surum GetStringFileInfo(Kaynak + "\" + Exe, "ProductVersion")
#define Site "https://github.com/mstfb1459-bit/ekran-kalemi"
#ifndef Cikti
  #define Cikti SourcePath + "..\indir"
#endif
#define CiktiAdi "EkranKalemi-Setup"
#define Simge SourcePath + "logo.ico"
#define Resim SourcePath + "logo.png"
#define YanResim SourcePath + "yan.png"
#define Kilit "Local\Corseus.EkranKalemi"
#define Veri "{localappdata}\Corseus\EkranKalemi"

#include "sablon.iss"

[Files]
Source: "{#Kaynak}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Corseus EkranKalemi"; Flags: uninsdeletevalue
