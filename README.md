# AgentMR

Windows için Tauri 2, Rust ve Svelte tabanlı yerel kod inceleme yardımcısı. İlk geliştirme sürümüdür. GitLab ve GitHub üzerinde açtığın incelemelerdeki bir yorumu seç, bağlamı kontrol et, bir CLI ile öneri hazırla ve dosya farkını incele.

## Kurulum

Windows 11, WebView2, Visual Studio C++ Build Tools ve Windows SDK, Rust stable MSVC, Git, Node.js 24 ve pnpm 11 kullanılarak geliştirildi.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

Tarayıcıda yalnızca örnek ekranları görmek için `pnpm dev` çalıştır. Masaüstü sürümünü tek bir çalıştırılabilir dosya olarak derlemek için aşağıdaki komutları kullan.

```sh
pnpm build
cargo build --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
```

Windows çıktısı `src-tauri/target/release/agent-mr.exe` yolunda oluşur. Kurulum için [son GitHub sürümündeki](https://github.com/rifkikesepara/agent-mr/releases/latest) x64 kurulum dosyasını kullan. Güncelleyici imzası, Windows Authenticode sertifikasından ayrıdır.

## MesAI ve sağlayıcılar

AgentMR 0.2.0 ve MesAI 2.1.2 veya sonraki sürümlerini aynı Windows kullanıcısında varsayılan konumlarına kur. İki uygulamanın yan menüsünde diğerini açan bir düğme bulunur.

MesAI'de **GitLab ve Jira erişimini paylaş** seçeneği isteğe bağlıdır. Etkinleştirildiğinde MesAI, uygun HTTPS GitLab ve Jira Cloud hesaplarını geçerli Windows kullanıcısına bağlı DPAPI şifrelemesiyle paylaşır. AgentMR açılışta, yeniden odaklanıldığında ve yenilemede bu kaydı kontrol eder. Eşleşen yerel Git hesabı önceliklidir. Jira kartını açarken **MesAI hesabıyla oku** seçeneğini kullan. GitHub ayrı bağlanır. Jenkins ve model anahtarları aktarılmaz.

Paylaşımı kapatmak yeni istekleri engeller. Önceden yüklenmiş yorum ve görevlerin geçmişini temizlemez. Aynı Windows kullanıcısının yetkileriyle çalışan diğer yazılımlar da DPAPI kayıtlarına erişebilir. Paylaşılan tokenın asıl izinleri değişmez.

**Sağlayıcılar** ekranında eksik CLI için **Yükle** düğmesini kullan. Kurulumu onayladığında WinGet resmi paket kimlikleriyle çalışır. Desteklenen paketler OpenAI.Codex, Anthropic.ClaudeCode ve Google.AntigravityCLI. Oturum açma sağlayıcının kendi aracında yapılır.

## GitHub güncellemeleri

Her açılışta GitHub Releases üzerinden son sürüm denetlenir. **Ayarlar** ekranından elle denetleyebilir veya otomatik kurulumu açabilirsin. Yeni sürüm otomatik yüklenirse uygulama yeniden başlar. Varsayılan olarak kurulum onay bekler.

Yayıncı sürümü package.json, Cargo.toml ve tauri.conf.json içinde aynı değere getirir. Özel anahtarın yolu TAURI_SIGNING_PRIVATE_KEY ortam değişkeninden sağlanır. Anahtarı depoya ekleme. `pnpm tauri build --ci` ardından `node scripts/manifest.mjs` çalıştır. Kurulum dosyasını, .sig ve latest.json dosyalarını ilgili vX.Y.Z etiketli GitHub sürümüne birlikte ekle. Farklı bir depo için kendi anahtarını, uç noktanı ve izin verilen indirme kaynağını yapılandır.

## İlk kullanım

1. Hesap bağlamadan gelen kutusundaki örneklerden birini aç. Örnekler gerçek sağlayıcılara gönderilmez.
2. Masaüstünde **Hesap bağla** üzerinden GitLab.com, şirket GitLab sunucusu veya GitHub.com hesabını ekle. Yalnızca güvendiğin HTTPS sunucusunu kullan. GitLab için API okuma, GitHub için hedef depoda PR ve genel yorum okuma yetkileri gerekir. Git işlemlerinin yazma yetkisi istenmez. Yenileme elle başlatılır.
3. Sağlayıcılar ekranında mevcut CLI sürümlerini kontrol et. Codex, Claude Code veya Antigravity oturumunu önceden terminalde aç. Deneysel Antigravity desteği plan modu, sandbox ve stream-json özelliklerini gerektirir.
4. Bir yorum dizisi seç. Ek bağlamı elle yazabilir veya kişisel Jira Cloud REST isteğiyle başlık ve açıklamayı alabilirsin. Kart yazma işlemi yok. Kişisel erişim yalnızca kurumun izin verdiği ortamlarda kullanılmalı. Dağıtım için yetkilendirme incelemesi sürüyor.
5. **Analiz et** yalnızca yorum bağlamını gönderir. **Düzeltme öner** için güvendiğin yerel depoda aynı kaynak commit’ini aç ve dosyayı doğrula. Gönderilecek metni ve kaynak kodunu kontrol et. Seçilen CLI sağlayıcısı bunları kendi sunucularında işleyebilir.
6. Öneri tek bir benzersiz metin bölümüyle sınırlıdır. Alt görev menüsünden test önerisi veya kod incelemesi iste. Kitin rol, devir ve paralellik limitleri geçerlidir. Birden fazla uygun CLI varsa aynı öneriyi paralel inceleyebilirler. Bu adım ek token tüketir.
7. Farkı inceledikten sonra dosyayı uygula. Otomatik commit varsayılan olarak kapalıdır. Açarsan onaylanan dosya eşleşen kaynak dalında tek başına commit edilir. Testler kendiliğinden çalışmaz. Güvenilir depolarda kullan, yerel Git kancaları çalışabilir. Push yapılmaz.

## Veriler ve sınırlar

- Git tokenları başarılı bağlantıdan sonra Windows kimlik kasasında tutulur. Jira kimlik bilgileri istekle sınırlıdır. Bağlantıları ve görev geçmişini Ayarlar üzerinden ayrı ayrı kaldırabilirsin.
- Hesap etiketleri, klasörler, kitler ve son 150 görev kaydı uygulamanın yerel SQLite dosyasındadır. Öneri ve kod parçaları şifrelenmeden saklanır. Gizli bilgi içeren kodu veya kartı göndermeden önce incele.
- Agent Kit düzenleyicisi YAML ve JSON kabul eder. [Örnek kit](kits/default.yaml) ile başla. Özel komut ve skill dosyaları çalıştırılmaz.
- Aday sıralaması ölçülmüş tüketim, tahmini bağlam, başarısız denemeler ve süreyi kullanır. Yeterli geçmiş yoksa kit sırası belirleyicidir. Bütçe bir ön tahmindir. Modelin kesin tüketimini sınırlamaz. Başarı ölçümü şu anda CLI sonucuna dayanır.
- Güvenlik kontrolleri tam işletim sistemi izolasyonu sağlamaz. Yalnızca güvendiğin CLI kurulumlarını ve depoları kullan. Aynı dosyada bekleyen değişiklik, uyumsuz origin veya SHA ve proje dışına çıkan yol reddedilir. En çok 32 KB olan desteklenen UTF-8 kaynakları kullan. Fork eşleştirmesi, GitLab alt dizin kurulumları ve tüm sayfalama uçları desteklenmez.
- Henüz geliştirilmekte olanlar arasında worktree üzerinde paralel kod yazma, otomatik testler, çakışma yönetimi, proje otomasyonu, turbo mod, uzaktan erişim ve uzak Git yazma işlemleri bulunur.

## Yerel kitler

Agent Kit ekranında yerel deponun tam yolunu gir ve **Klasörden kit ekle** düğmesine bas. Etkin kit seçimi uygulama genelinde geçerlidir. Klasör yolu YAML içindeki `folder` alanında saklanır. Kit güncellendiğinde bir sonraki görevde belgeler yeniden okunur.

Desteklenen yollar `.claude/rules/*.md`, `.claude/skills/*/SKILL.md`, `.claude/workflows/*.md` ve `.claude/agents/*.md`. En fazla 512 UTF-8 belge ve toplam 8 MB okunur. Betikler ve ayar dosyaları yüklenmez.

Görev ekranında dosya, başlık, yorum ve ek talimatla eşleşen en fazla dört belge önerilir. Bir iş akışı veya ajan belgesini önermek için ek talimata `/dosya-adı` yazıp **Yeniden öner** düğmesine bas. İstersen belgeleri elle seç. Tüm kurallar otomatik eklenmez. **Gönderilecek bağlam** bölümünü kontrol et. Seçilen metinler görev ve takip eden incelemeler için CLI'a iletilir.

## Doğrulama

```sh
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```

Testler ağ kullanmadan yönlendirme, izin, bütçe, Jira metni, dosya eşleşmesi ve geçici depoda commit davranışını kontrol eder. Canlı platform oturumları ve model çağrıları bu testlerin kapsamı dışındadır.
