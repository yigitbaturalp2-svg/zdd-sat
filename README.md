# zddsat: ZDD tabanlı SAT çözümünde deneysel kapsam açığı

**Hüseyin Baturalp Yiğit · 23291030 · Formal Diller ve Otomata**

Klauz kümesini tek bir ZDD (sıfır bastırılmış karar diyagramı) içinde tutup
değişken eleyen SAT çözümü (Chatalic ve Simon'un ZRes yöntemi) için
literatürde belirtilen açıklardan birini kapatmaya çalıştım: **deneysel kapsam
açığı**. Bu yöntemin güncel deneysel tabanı tek bir formül ailesinden, güvercin
yuvasından oluşuyor ([van Dijk vd. 2018](https://doi.org/10.48550/arXiv.1805.03496)).
Aynı çalışmada yalnızca üç eleme stratejisi denenmiş, literal sırası hiç
değiştirilmemiş. Bu yüzden iş, **sıra seçimi açığına** da kısmen dokunuyor.

Bu çalışmada yaptıklarım:

1. Rust ile sıfırdan bir ZDD paketi ve ZRes çözücüsü yazdım (dış bağımlılık yok).
2. Beş formül ailesinde ölçtüm: güvercin yuvası, Urquhart (rastgele 3-düzenli
   grafta Tseitin), kesik satranç tahtası, 4×n ızgarada Tseitin ve eşik oranında
   rastgele 3-SAT.
3. Literal sırasını (ZDD değişken sırası) ve eleme sırasını ayrı ayrı
   değiştirdim. Böylece Mengel'in (2023) BDD için kanıtladığı "iki sıra farklı
   seçilmeli" sonucunu ZDD klauz kümelerinde sınadım.
4. Aynı eleme kuralını açık klauz listesiyle uygulayan klasik Davis-Putnam
   çözücüsüyle ve CDCL çözücüsü CaDiCaL 1.9.5 ile karşılaştırdım.

## Sonuçlar özeti

Beş ailede 327 koşu yapıldı (her koşuya 20 saniye süre verildi). Çözülen 48
farklı örneğin hiçbirinde çözücüler arasında SAT/UNSAT çelişkisi çıkmadı.

| Aile | En iyi ZDD yapılandırması (eleme / literal) | ZDD'nin çözdüğü en büyük boyut | Açık DP | CaDiCaL |
|---|---|---:|---:|---:|
| Güvercin yuvası (n yuva) | devrik / girdi | **32** (1056 değişken, 11.8 s) | 6 | 10 |
| Urquhart (köşe sayısı) | minderece / bfs | **1280** (1920 değişken, 6.6 s) | 20 | 80 |
| Kesik satranç tahtası (n×n) | sirali / bfs | **32** (8.3 s) | 6 | 12 |
| Tseitin ızgarası (4×n) | sirali / girdi | 1024 (14.2 s) | 64 | 1024 (5.7 s) |
| Rastgele 3-SAT (değişken) | minderece / bfs | 45 | 45 | 70 (1 ms'den kısa) |

Bütün yapılandırmaların tabloları [`sonuclar/OZET.md`](sonuclar/OZET.md) dosyasında.

### Bulgu 1: Mengel'in iki sıra sonucu ZDD'de de görülüyor

Mengel (2023), BDD ile kova elemesinin güvercin yuvasını polinom zamanda
çürüttüğünü, ama bunun yalnızca diyagram sırası ile eleme sırası *farklı*
seçildiğinde mümkün olduğunu kanıtladı: satır sıralı BDD ile sütun sıralı
eleme gerekir. Aynı kurguyu ZDD klauz kümesinde denedim. Literal sırası
güvercin öncelikli (satır), eleme sırası yuva öncelikli (sütun):

| n | Değişken | Klauz | ZDD satır/sütun | Tepe ZDD düğümü | n³/2 | En büyük klauz kümesi | ZDD satır/satır | Açık DP | CaDiCaL |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 6 | 42 | 133 | 1 ms | 149 | 108 | 1.73e+02 | 61 ms | 1.6 s | 2 ms |
| 8 | 72 | 297 | 4 ms | 325 | 256 | 6.39e+02 | > 20 s | > 20 s | 142 ms |
| 10 | 110 | 561 | 12 ms | 603 | 500 | 2.47e+03 | — | — | 18.6 s |
| 12 | 156 | 949 | 32 ms | 993 | 864 | 1.01e+04 | — | — | > 20 s |
| 16 | 272 | 2193 | 173 ms | 2227 | 2048 | 1.82e+05 | — | — | — |
| 20 | 420 | 4221 | 638 ms | 4181 | 4000 | 3.29e+06 | — | — | — |
| 24 | 600 | 7225 | 1.9 s | 7049 | 6912 | 5.83e+07 | — | — | — |
| 28 | 812 | 11397 | 5.0 s | 10995 | 10976 | 1.01e+09 | — | — | — |
| 32 | 1056 | 16929 | 11.8 s | 16165 | 16384 | 1.75e+10 | — | — | — |

- Tepe ZDD boyutu neredeyse tam olarak **n³/2** izliyor. Bu tepe elemenin
  ortasında oluşuyor, başlangıçta değil. Mengel'in BDD için verdiği O(n³)
  sınırıyla aynı biçimde. Bu kanıt değil, ölçüm.
- Aynı ZDD'nin temsil ettiği klauz sayısı üstel büyüyor: n = 32'de
  1.75·10¹⁰ klauz yaklaşık 16 bin düğümde duruyor.
- Süre 20 → 32 arasında yaklaşık n⁶ ile büyüyor. Bryant (2023) BDD kanıtlarının
  ölçeklenmesini O(n⁵) olarak bildirmişti.
- İki sıra aynı seçilince ZDD çok erken takılıyor: satır/satır n = 8'de 20
  saniyeyi geçiyor, sütun/sütun en fazla n = 10'a çıkıyor. Bu, Mengel'in
  BDD'deki gözlemiyle aynı yönde: iki sıradan biri tek başına yetmiyor. Sıraları ters kurmak (sütun sıralı
  ZDD, satır sıralı eleme) da aynı başarıyı veriyor (n = 32, 9.9 s).
- Karşılaştırma için: van Dijk vd. (2018) en iyi stratejileriyle n = 20'ye
  ulaşmış ve bunun 209 saniye sürdüğünü bildirmiş. Burada n = 20 0.64 saniye,
  ve n = 32'ye çıkılabiliyor. Donanım ve uygulama farklı olduğu için asıl
  karşılaştırılabilir olan ölçeklenmenin biçimi.

### Bulgu 2: açgözlü sezgi ailelere göre zıt davranıyor

`minderece` (her adımda en az rezolvent üreten değişken) Urquhart
formüllerinde en iyi seçim: 1280 köşeye (1920 değişken) kadar 15 saniyenin
altında kalıyor. Statik sıralı eleme 160–320'de takılıyor. Kesik satranç
tahtasında ve güvercin yuvasında ise aynı sezgi en kötüsü: satrançta n = 10'da,
güvercinde n = 8'de takılıyor. Statik bir sıra (satranç için `sirali / bfs`)
satrancı n = 32'ye kadar çözüyor. Tek bir eleme sezgisi bütün ailelerde iyi
değil. Sırayı ve zamanlamayı otomatik seçen bir katman bu yüzden gerekli;
Bryant ve Heule (2023) de BDD tarafında bunu açık soru olarak bırakmıştı.

### Bulgu 3: literal sırası önemli ve hiç denenmemişti

Eleme stratejisi sabitken yalnızca literal sırasını değiştirmek sonucu büyük
ölçüde değiştiriyor:

- Kesik satranç tahtasında `sirali` eleme: `rastgele` sırayla n = 6, `girdi`
  sırasıyla n = 20, `bfs` sırasıyla n = 32 (denenen en büyük boyut).
- Tseitin ızgarasında `sirali` eleme: `rastgele` sırayla 256, `girdi` ve
  `bfs` ile 1024 (denenen en büyük boyut).
- Urquhart'ta `sirali` eleme: `bfs` 160'ta, `girdi` 320'de takılıyor. Yani bfs
  her zaman en iyi değil.

### Bulgu 4: ZDD nerede kazanıyor, nerede kaybediyor

- Rezolüsyon için zor bilinen ailelerde (güvercin yuvası,
  Urquhart, kesik satranç tahtası) ZDD, CaDiCaL'dan 2.7 ile 16 kat daha büyük
  örnekleri çözüyor. Açık klauz listesiyle aynı eleme (açık DP) en fazla n = 6
  güvercine çıkabiliyor. İki çözücü aynı eleme kuralını kullandığı için fark,
  klauzların nasıl saklandığından geliyor.
- Ağaç genişliği küçük Tseitin ızgarasında ikisi de 1024'e ulaşıyor, CaDiCaL
  daha hızlı.
- Yapısız rastgele 3-SAT'ta ZDD'nin açık DP'ye üstünlüğü
  yok (ikisi de 45 değişkende kalıyor). CaDiCaL 70 değişkeni 1 ms'den kısa
  sürede çözüyor. Sıkıştırmanın tutunacağı bir yapı olmadığında ZDD tek başına
  bir şey kazandırmıyor.

## Yöntem

Her x değişkeni için iki ZDD değişkeni vardır: `2r` (x) ve `2r+1` (¬x). Burada
`r`, x'in literal sırasındaki yeridir. Bir klauz, literallerinin kümesidir.
Klauz kümesi bu kümelerden oluşan bir ailedir. x'i elemek için önce aile üçe
ayrılır:

```
F = x·F1 ∪ ¬x·F2 ∪ F0
F' = F0 ∪s (F1 ×s F2)
```

- `F1 ×s F2`: x üzerinden bütün rezolventler. Tek bir ZDD işlemi olarak
  hesaplanır. Çarpım sırasında kapsanan klauzlar ve x ∨ ¬x içeren totolojiler
  özyinelemenin içinde silinir, tam çarpım hiç kurulmaz
  ([`carpim_min`](src/zdd.rs)).
- `∪s`: kapsamasız birleşim, yani `minimal(F ∪ G)`
  ([`birlesim_min`](src/zdd.rs)).
- Ailede boş klauz çıkarsa formül UNSAT, aile boşalırsa SAT'tır.

İlk denemede kapsamayı çarpımdan sonra ayrı bir adımda yaptım. Canlı ZDD birkaç
bin düğümde kaldığı hâlde ara sonuçlar tabloyu milyonlarca ölü düğümle
dolduruyordu ve güvercin yuvası 8'de bile sınır aşılıyordu. Çarpımla kapsamayı
birleştirmek ve adımlar arasında çöp toplamak (`topla`) bu sorunu çözdü.

### Sıralar

| Literal sırası (`--sira`) | Anlamı |
|---|---|
| `girdi` | DIMACS'taki değişken numarası sırası |
| `rastgele` | Sabit tohumla karıştırılmış sıra |
| `bfs` | Değişken komşuluk grafında Cuthill-McKee türü genişlik öncelikli sıra |
| `devrik` | Formülün iki boyutlu yerleşiminin sütun öncelikli sırası |

| Eleme sırası (`--eleme`) | Anlamı |
|---|---|
| `sirali` | Literal sırasıyla aynı: ZDD'nin en üstündeki değişken elenir (ZRes) |
| `minderece` | Her adımda `p·q − p − q` değeri en küçük değişken (p, q: x ve ¬x geçen klauz sayısı, ZDD üzerinde tek geçişte sayılır) |
| `girdi`, `devrik` | Literal sırasından **bağımsız** sabit bir sıra |

`devrik` sırası, yapısı iki boyutlu olan ailelerde tanımlıdır. Güvercin
yuvasında değişkenler güvercin öncelikli numaralanır (`p(i,j) = i·n + j + 1`),
devrik sıra ise yuva önceliklidir. Satranç ve ızgarada kenar değişkenleri satır
öncelikli numaralanır, devrik sıra sütun öncelikli dizer. Sıra, DIMACS
dosyasında `c devrik ...` satırı olarak saklanır.

## Kurulum ve çalıştırma

```bash
cargo build --release
./target/release/zddsat uret guvercin 20 > php20.cnf
./target/release/zddsat coz php20.cnf --sira girdi --eleme devrik
```

Tüm deneyi yeniden üretmek için (CaDiCaL karşılaştırması isteğe bağlıdır):

```bash
python3 -m venv .araclar/py && .araclar/py/bin/pip install python-sat
./target/release/zddsat deney --sure 20 --cikti sonuclar/sonuclar.csv \
    --cdcl deney/cdcl.py --python .araclar/py/bin/python
./target/release/zddsat tablo sonuclar/sonuclar.csv > sonuclar/OZET.md
```

Her koşu ayrı bir alt süreçte çalışır. 20 saniyede bitmeyen ya da 16 milyon
düğümlük tablo sınırını aşan yapılandırma o ailede daha büyük boyutlarda
denenmez. Ham ölçümler [`sonuclar/sonuclar.csv`](sonuclar/sonuclar.csv),
bütün tablolar [`sonuclar/OZET.md`](sonuclar/OZET.md) dosyasında.

## Doğruluk

```bash
cargo test --release
```

- ZDD işlemlerinin hepsi (birleşim, çarpım, kapsamasız birleşim ve çarpım,
  minimal, nonsuperset, totoloji silme, restrict, sayma, çöp toplama) 400
  rastgele aile üzerinde kaba kuvvet küme işlemleriyle karşılaştırılıyor.
- Çözücü, 600 rastgele CNF'de 5 eleme × 4 literal sırasının 20 birleşiminin
  hepsinde ve açık DP'de kaba kuvvetle aynı sonucu veriyor.
- Aile üreteçlerinin UNSAT olması gereken örnekleri UNSAT çıkıyor. DIMACS'a
  yazıp okuyunca devrik sıra korunuyor ve bir permütasyon oluyor.
- Deneyde aynı örneği çözen bütün yöntemler (ZDD yapılandırmaları, açık DP, CaDiCaL) her seferinde aynı SAT/UNSAT sonucunu verdi.

## Sınırlar

- Ölçümler tek makinede (Apple Silicon Mac), tek çekirdekte, her örnek için tek
  koşu ve tek tohumla alındı. Süreler mutlak değil, karşılaştırma içindir.
- van Dijk vd. ile süre karşılaştırması farklı donanım ve farklı uygulama
  arasındadır. Asıl karşılaştırılabilir olan, ölçeklenmenin biçimidir.
- `devrik` sırası ailenin yapısından gelir, otomatik bulunmaz. İki sırayı
  otomatik seçmek hâlâ açık bir sorundur; buradaki sonuçlar yalnızca bu
  seçimin ne kadar önemli olduğunu gösteriyor.
- Çözücü UNSAT ispatı üretmez (o ayrı bir açık).
- Açık DP'deki kapsama denetimi basit tutuldu. Daha iyi veri yapılarıyla
  hızlanabilir, ama klauz sayısındaki üstel büyüme değişmez.

## Kaynaklar

- P. Chatalic, L. Simon. *ZRes: the old Davis-Putnam procedure meets ZBDDs.* CADE 2000.
- T. van Dijk vd. 2018, ZDD tabanlı çoklu rezolüsyonun yeniden ele alınması (ön baskı). [arXiv:1805.03496](https://doi.org/10.48550/arXiv.1805.03496)
- S. Mengel. SAT 2023. [doi:10.4230/LIPIcs.SAT.2023.16](https://doi.org/10.4230/LIPIcs.SAT.2023.16)
- R. E. Bryant, M. J. H. Heule. 2023. [doi:10.1145/3595295](https://doi.org/10.1145/3595295)
- R. E. Bryant. 2023 (ön baskı). [arXiv:2306.10337](https://doi.org/10.48550/arXiv.2306.10337)
- A. Urquhart. *Hard examples for resolution.* JACM 1987.
- A. Haken. *The intractability of resolution.* TCS 1985.
