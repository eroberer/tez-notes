# Tez'i SCCM ile dağıtma

Bu belge, Tez'i Microsoft Configuration Manager (SCCM) ile kuran BT ekipleri içindir. Kişisel kullanım için taşınabilir zip yeterlidir.

## Paket

Her [sürümde](https://github.com/eroberer/tez-notes/releases/latest) üç dosya bulunur (`<sürüm>` örneği: `1.0.26`):

| Dosya | İçerik |
| --- | --- |
| `tez-v<sürüm>-windows-x64.msi` | Kurulum paketi |
| `tez-v<sürüm>-windows-x64.msi.sha256` | MSI'ın SHA-256 özeti |
| `tez-v<sürüm>-windows-x64.msi.json` | ProductCode, UpgradeCode, sürüm ve SHA-256 |

- Windows 10 ve 11, yalnızca 64-bit. Bütün kullanıcılar için kurulur, yönetici (SCCM'de SYSTEM) hakkı ister.
- **Yayımlanan `tez.exe` ve MSI şu an imzasızdır.** Kendi sertifikanızla imzalamak için [İmzalama](#imzalama) bölümüne bakın.
- Tez ağa bağlanmaz, güncelleme denetlemez. Yeni sürümler yalnızca sizin dağıtımınızla gelir.

MSI şunları kurar:

| Ne | Nereye |
| --- | --- |
| Program ve lisans metinleri | `C:\Program Files\Tez` |
| Başlat menüsü kısayolu (tüm kullanıcılar) | `C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Tez.lnk` |
| `InstallDir` ve `Version` değerleri | `HKLM\Software\Tez` |

Masaüstü kısayolu, servis, zamanlanmış görev ve custom action yoktur.

## Komutlar

Aşağıda `tez.msi`, indirdiğiniz MSI'ın adıdır.

Kurulum ve yükseltme (aynı komut):

```bat
msiexec /i tez.msi /qn /norestart /l*v C:\Windows\Temp\tez-install.log
```

Kaldırma (`{ProductCode}` yerine JSON dosyasındaki değer, süslü parantezlerle birlikte):

```bat
msiexec /x {ProductCode} /qn /norestart
```

- Yeni sürüm eskisini kendisi kaldırır; önceden kaldırma komutu çalıştırmayın. SCCM'de supersedence tanımlarsanız **Uninstall** seçeneğini işaretlemeyin.
- Eski bir sürüm yenisinin üzerine kurulmaz: kurulum 1603 koduyla durur, nedeni günlüğe yazılır. Eski sürüme dönmek için önce yeni sürümü kaldırın.
- Yükseltme yarıda kalırsa Windows Installer eski sürümü geri getirir.

## Detection rule

**Önerilen: MSI ProductCode ve sürüm.** Detection Method türü *Windows Installer*, Product code JSON dosyasındaki `productCode`. "This MSI product code must exist on the target system and the following condition must be met" seçeneğiyle *Version*, *Greater than or equal to*, `<sürüm>`.

ProductCode her derlemede değişir. MSI'ı kendiniz ürettiyseniz GitHub'dakinin değil, **kendi JSON dosyanızın** ProductCode'unu kullanın. UpgradeCode hiç değişmez: `{391A79DE-8693-4BF1-839A-3378517968D5}`.

**Alternatif: dosya sürümü.** Tür *File System*, klasör `%ProgramFiles%\Tez`, dosya `tez.exe`, özellik *Version*, *Greater than or equal to*, `<sürüm>.0` (örneğin `1.0.26.0`). Kuralı 32-bit uygulama olarak işaretlemeyin. MSI yeniden üretilse de bu kural değişmez.

## Dönüş kodları

SCCM, MSI dağıtım türlerinde bu kodları kendisi tanır:

| Kod | Anlamı | SCCM türü |
| --- | --- | --- |
| 0 | Başarılı | Success |
| 3010 | Başarılı, yeniden başlatma gerekiyor | Soft Reboot |
| 1641 | Başarılı, yeniden başlatma başlatıldı | Hard Reboot |
| 1618 | Başka bir kurulum sürüyor, sonra yeniden denenir | Fast Retry |

`/norestart` kullanıldığı için 1641 beklenmez.

## Yükseltme sırasında Tez açıksa

Sessiz kurulumda (`/qn`) kullanıcıya soru sorulmaz. Windows Installer, kullanımdaki `tez.exe`yi Restart Manager ile kapatmaya çalışır. Kapatamazsa dosya bilgisayar yeniden başlatılınca değişir ve kurulum 3010 döndürür; o zamana kadar açık olan pencere eski sürümle çalışır. Tez kurulumdan sonra kendiliğinden açılmaz.

Tez yazılanları yarım saniyede bir kaydeder; pencere kapatıldığında en fazla son yarım saniyede yazılanlar ve henüz kaydedilmemiş kart penceresi kaybolur. Kullanıcının işi bölünmesin diye SCCM'in "çalışan exe" denetimini kullanın:

1. Dağıtım türünün özelliklerinde **Install Behavior** sekmesini açın, **Add** ile `tez.exe` ekleyin (görünen ad: Tez).
2. *Available* dağıtımda Tez açıksa kurulum başlamaz, kullanıcıdan Tez'i kapatması istenir.
3. *Required* dağıtımda Tez'in son tarihte kapatılmasını istiyorsanız dağıtımın **Deployment Settings** sayfasında "Automatically close any running executables you specified on the install behavior tab of the deployment type properties dialog box" seçeneğini işaretleyin. İşaretlemezseniz Tez açıkken kurulum başarısız olur.

Uygulamayı bir task sequence içinden kuruyorsanız bu denetimi eklemeyin; Microsoft'a göre *Install Application* adımı başarısız olur. Denetim exe adına bakar; kullanıcının taşınabilir `tez.exe` kopyası da açıksa sayılır.

## İmzalama

`tez.exe` MSI'ın içinde olduğu için sıra önemlidir:

1. `tez.exe`yi imzalayın (taşınabilir zip'ten alın ya da [kaynaktan derleyin](../README.md#building-from-source)).
2. MSI'ı imzalı exe ile yeniden üretin.
3. MSI'ı imzalayın.

Gerekenler: Windows, .NET SDK, WiX **5.0.2** ve kullandığınız sürümün kaynak kodu (`git checkout v<sürüm>`).

```powershell
dotnet tool install --global wix --version 5.0.2

signtool sign /fd SHA256 /sha1 <sertifika parmak izi> /tr <zaman damgası adresi> /td SHA256 C:\imza\tez.exe
.\packaging\windows\build-msi.ps1 -ExePath C:\imza\tez.exe -Version <sürüm> -OutDir C:\imza\msi
signtool sign /fd SHA256 /sha1 <sertifika parmak izi> /tr <zaman damgası adresi> /td SHA256 C:\imza\msi\tez-v<sürüm>-windows-x64.msi
```

- MSI'ı imzalamak SHA-256 özetini değiştirir, ProductCode'u değiştirmez. Özeti imzadan sonra `Get-FileHash` ile yeniden alın.
- `-Version`, exe'nin sürümüyle aynı olmalıdır; değilse betik uyarır.
- Kendi MSI'ınız, aynı sürümün GitHub'daki MSI'ının yerine geçer; iki kayıt oluşmaz.
- AppLocker veya WDAC kullanıyorsanız imzalı exe için yayıncı kuralı, imzasız exe için dosya hash'i kuralı tanımlayın.

## Kullanıcı verileri

| Ne | Varsayılan yer |
| --- | --- |
| Notlar ve panolar | `Belgeler\tez\notes\tez.db` |
| Ekler | `Belgeler\tez\attachments` |
| Günlük yedekler | `Belgeler\tez\backups` |
| Klasör ayarı (kullanıcı yerleri değiştirdiyse) | `%APPDATA%\tez\locations.txt` |

- Veriler kullanıcıya özeldir. Kullanıcı klasörleri uygulamanın Ayarlar ekranından başka yere taşıyabilir.
- **Kurulum, yükseltme ve kaldırma bu dosyalara dokunmaz.** Tez kaldırılıp yeniden kurulduğunda notlar yerindedir. Her sürümde otomatik testle denetlenir.
- Verileri de silmek isterseniz bunu ayrıca ve kullanıcının onayıyla yapın; geri alınamaz.
- MSI ile kurulan Tez, taşınabilir kopyayla aynı verileri kullanır. Taşınabilir kopyayı MSI kaldırmaz; aynı verilerle aynı anda yalnızca biri açılabilir.
