//! Küçük bir ZDD (sıfır bastırılmış karar diyagramı) paketi.
//!
//! Bir ZDD, sonlu bir değişken kümesinin alt kümelerinden oluşan bir aileyi
//! temsil eder. Burada her alt küme bir klauzdur; değişkenler literallerdir.
//! Küçük değişken numarası köke daha yakındır.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Basit, hızlı bir karma fonksiyonu (anahtarlar yalnızca küçük tamsayılar).
#[derive(Default)]
pub struct Karma(u64);

impl Hasher for Karma {
    fn finish(&self) -> u64 {
        // murmur3 fmix64: alt bitlerin de iyi karışması için
        let mut h = self.0;
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51afd7ed558ccd);
        h ^= h >> 33;
        h = h.wrapping_mul(0xc4ceb9fe1a85ec53);
        h ^ (h >> 33)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_u8(&mut self, x: u8) {
        self.write_u64(x as u64);
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x9e3779b97f4a7c15);
    }
}

pub type Harita<K, V> = HashMap<K, V, BuildHasherDefault<Karma>>;

/// Düğüm numarası.
pub type Id = u32;
/// Boş aile: hiç klauz yok.
pub const BOS: Id = 0;
/// Yalnızca boş kümeyi içeren aile: {∅}, yani boş klauz.
pub const BIR: Id = 1;
const UC: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Dugum {
    v: u32,
    hi: Id,
    lo: Id,
}

// Önbellek işlem kodları
const OP_BIRLESIM: u8 = 0;
const OP_CARPIM: u8 = 1;
const OP_DISLA: u8 = 2;
const OP_ICER: u8 = 3;
const OP_MINIMAL: u8 = 4;
const OP_USTSIL: u8 = 5;
const OP_TOTSIL: u8 = 6;
const OP_BIRLESIM_MIN: u8 = 7;
const OP_CARPIM_MIN: u8 = 8;

pub struct Zdd {
    d: Vec<Dugum>,
    tekil: Harita<(u32, Id, Id), Id>,
    onbellek: Harita<(u8, Id, Id), Id>,
    /// Düğüm tablosu bu sayıyı aşarsa süreç 3 koduyla biter.
    pub sinir: usize,
    isaret: Vec<u32>,
    damga: u32,
    /// Çöp toplamada atılan düğümler (istatistik için).
    uretilen: usize,
}

impl Zdd {
    pub fn new(sinir: usize) -> Self {
        let uc = Dugum { v: UC, hi: 0, lo: 0 };
        Zdd {
            d: vec![uc, uc],
            tekil: Harita::default(),
            onbellek: Harita::default(),
            sinir,
            isaret: Vec::new(),
            damga: 0,
            uretilen: 0,
        }
    }

    /// Şimdiye kadar oluşturulan toplam düğüm sayısı (atılanlar dahil).
    pub fn toplam_dugum(&self) -> usize {
        self.d.len() + self.uretilen
    }

    /// Tabloda şu an duran düğüm sayısı.
    pub fn tablo_boyu(&self) -> usize {
        self.d.len()
    }

    pub fn onbellek_temizle(&mut self) {
        self.onbellek.clear();
    }

    #[inline]
    pub fn degisken(&self, f: Id) -> u32 {
        self.d[f as usize].v
    }
    #[inline]
    fn hi(&self, f: Id) -> Id {
        self.d[f as usize].hi
    }
    #[inline]
    fn lo(&self, f: Id) -> Id {
        self.d[f as usize].lo
    }

    pub fn mk(&mut self, v: u32, hi: Id, lo: Id) -> Id {
        if hi == BOS {
            return lo;
        }
        if let Some(&x) = self.tekil.get(&(v, hi, lo)) {
            return x;
        }
        if self.d.len() >= self.sinir {
            eprintln!("c düğüm sınırı aşıldı ({})", self.sinir);
            std::process::exit(3);
        }
        let id = self.d.len() as Id;
        self.d.push(Dugum { v, hi, lo });
        self.tekil.insert((v, hi, lo), id);
        id
    }

    /// Tek bir kümeden oluşan aile.
    pub fn kume(&mut self, elemanlar: &[u32]) -> Id {
        let mut e = elemanlar.to_vec();
        e.sort_unstable();
        e.dedup();
        let mut f = BIR;
        for &v in e.iter().rev() {
            f = self.mk(v, f, BOS);
        }
        f
    }

    /// F ∪ G
    pub fn birlesim(&mut self, f: Id, g: Id) -> Id {
        if f == BOS {
            return g;
        }
        if g == BOS || f == g {
            return f;
        }
        let (f, g) = if f < g { (f, g) } else { (g, f) };
        if let Some(&r) = self.onbellek.get(&(OP_BIRLESIM, f, g)) {
            return r;
        }
        let (fv, gv) = (self.degisken(f), self.degisken(g));
        let r = if fv < gv {
            let lo = self.birlesim(self.lo(f), g);
            self.mk(fv, self.hi(f), lo)
        } else if gv < fv {
            let lo = self.birlesim(f, self.lo(g));
            self.mk(gv, self.hi(g), lo)
        } else {
            let hi = self.birlesim(self.hi(f), self.hi(g));
            let lo = self.birlesim(self.lo(f), self.lo(g));
            self.mk(fv, hi, lo)
        };
        self.onbellek.insert((OP_BIRLESIM, f, g), r);
        r
    }

    /// Klauz dağıtımı (Knuth'un join işlemi): { a ∪ b : a ∈ F, b ∈ G }
    pub fn carpim(&mut self, f: Id, g: Id) -> Id {
        if f == BOS || g == BOS {
            return BOS;
        }
        if f == BIR {
            return g;
        }
        if g == BIR {
            return f;
        }
        let (f, g) = if f < g { (f, g) } else { (g, f) };
        if let Some(&r) = self.onbellek.get(&(OP_CARPIM, f, g)) {
            return r;
        }
        let (fv, gv) = (self.degisken(f), self.degisken(g));
        let r = if fv < gv {
            let hi = self.carpim(self.hi(f), g);
            let lo = self.carpim(self.lo(f), g);
            self.mk(fv, hi, lo)
        } else if gv < fv {
            let hi = self.carpim(f, self.hi(g));
            let lo = self.carpim(f, self.lo(g));
            self.mk(gv, hi, lo)
        } else {
            let (f1, f0, g1, g0) = (self.hi(f), self.lo(f), self.hi(g), self.lo(g));
            let a = self.carpim(f1, g1);
            let b = self.carpim(f1, g0);
            let c = self.carpim(f0, g1);
            let ab = self.birlesim(a, b);
            let hi = self.birlesim(ab, c);
            let lo = self.carpim(f0, g0);
            self.mk(fv, hi, lo)
        };
        self.onbellek.insert((OP_CARPIM, f, g), r);
        r
    }

    /// Kapsamasız birleşim (Chatalic ve Simon): minimal(F ∪ G).
    /// F ve G'nin kendisi minimal olmalıdır.
    pub fn birlesim_min(&mut self, f: Id, g: Id) -> Id {
        if f == BOS {
            return g;
        }
        if g == BOS || f == g {
            return f;
        }
        if f == BIR || g == BIR {
            return BIR;
        }
        let (f, g) = if f < g { (f, g) } else { (g, f) };
        if let Some(&r) = self.onbellek.get(&(OP_BIRLESIM_MIN, f, g)) {
            return r;
        }
        let (fv, gv) = (self.degisken(f), self.degisken(g));
        let r = if fv < gv {
            let lo = self.birlesim_min(self.lo(f), g);
            let hi = self.ustsil(self.hi(f), lo);
            self.mk(fv, hi, lo)
        } else if gv < fv {
            let lo = self.birlesim_min(f, self.lo(g));
            let hi = self.ustsil(self.hi(g), lo);
            self.mk(gv, hi, lo)
        } else {
            let lo = self.birlesim_min(self.lo(f), self.lo(g));
            let h = self.birlesim_min(self.hi(f), self.hi(g));
            let hi = self.ustsil(h, lo);
            self.mk(fv, hi, lo)
        };
        self.onbellek.insert((OP_BIRLESIM_MIN, f, g), r);
        r
    }

    /// Kapsamasız, totolojisiz çarpım: minimal(totsil(F ⊗ G)).
    /// ZRes'teki rezolüsyon adımı budur; tam çarpım hiç kurulmaz.
    /// F ve G minimal ve totolojisiz olmalıdır.
    pub fn carpim_min(&mut self, f: Id, g: Id) -> Id {
        if f == BOS || g == BOS {
            return BOS;
        }
        if f == BIR {
            return g;
        }
        if g == BIR {
            return f;
        }
        let (f, g) = if f < g { (f, g) } else { (g, f) };
        if let Some(&r) = self.onbellek.get(&(OP_CARPIM_MIN, f, g)) {
            return r;
        }
        let (fv, gv) = (self.degisken(f), self.degisken(g));
        let (v, lo, mut hi) = if fv != gv {
            let (a, b, v) = if fv < gv { (f, g, fv) } else { (g, f, gv) };
            let lo = self.carpim_min(self.lo(a), b);
            let hi = self.carpim_min(self.hi(a), b);
            (v, lo, hi)
        } else {
            let (f1, f0, g1, g0) = (self.hi(f), self.lo(f), self.hi(g), self.lo(g));
            let lo = self.carpim_min(f0, g0);
            let a = self.carpim_min(f1, g1);
            let b = self.carpim_min(f1, g0);
            let c = self.carpim_min(f0, g1);
            let ab = self.birlesim_min(a, b);
            (fv, lo, self.birlesim_min(ab, c))
        };
        if v % 2 == 0 {
            hi = self.disla(hi, v + 1); // x ∨ ¬x içeren klauzlar
        }
        let hi = self.ustsil(hi, lo);
        let r = self.mk(v, hi, lo);
        self.onbellek.insert((OP_CARPIM_MIN, f, g), r);
        r
    }

    /// Çöp toplama: köklerden erişilemeyen düğümleri atar, numaraları sıkıştırır.
    /// Kökler yerinde güncellenir. Önbellek temizlenir.
    pub fn topla(&mut self, kokler: &mut [Id]) {
        let mut canli = vec![false; self.d.len()];
        let mut yigin: Vec<Id> = kokler.to_vec();
        while let Some(n) = yigin.pop() {
            if n <= BIR || canli[n as usize] {
                continue;
            }
            canli[n as usize] = true;
            yigin.push(self.hi(n));
            yigin.push(self.lo(n));
        }
        let mut yeni = vec![0 as Id; self.d.len()];
        yeni[1] = BIR;
        let mut d = Vec::with_capacity(canli.iter().filter(|&&c| c).count() + 2);
        d.push(self.d[0]);
        d.push(self.d[1]);
        let mut tekil = Harita::default();
        for i in 2..self.d.len() {
            if canli[i] {
                let n = self.d[i];
                let m = Dugum { v: n.v, hi: yeni[n.hi as usize], lo: yeni[n.lo as usize] };
                let id = d.len() as Id;
                d.push(m);
                tekil.insert((m.v, m.hi, m.lo), id);
                yeni[i] = id;
            }
        }
        self.uretilen += self.d.len() - d.len();
        self.d = d;
        self.tekil = tekil;
        self.onbellek = Harita::default();
        self.isaret = Vec::new();
        for k in kokler.iter_mut() {
            *k = yeni[*k as usize];
        }
    }

    /// v'yi içermeyen kümeler.
    pub fn disla(&mut self, f: Id, v: u32) -> Id {
        let fv = self.degisken(f);
        if fv > v {
            return f;
        }
        if fv == v {
            return self.lo(f);
        }
        if let Some(&r) = self.onbellek.get(&(OP_DISLA, f, v)) {
            return r;
        }
        let hi = self.disla(self.hi(f), v);
        let lo = self.disla(self.lo(f), v);
        let r = self.mk(fv, hi, lo);
        self.onbellek.insert((OP_DISLA, f, v), r);
        r
    }

    /// v'yi içeren kümeler, v çıkarılmış olarak.
    pub fn icer(&mut self, f: Id, v: u32) -> Id {
        let fv = self.degisken(f);
        if fv > v {
            return BOS;
        }
        if fv == v {
            return self.hi(f);
        }
        if let Some(&r) = self.onbellek.get(&(OP_ICER, f, v)) {
            return r;
        }
        let hi = self.icer(self.hi(f), v);
        let lo = self.icer(self.lo(f), v);
        let r = self.mk(fv, hi, lo);
        self.onbellek.insert((OP_ICER, f, v), r);
        r
    }

    /// Kapsanan klauzları siler: yalnızca içerme bakımından minimal kümeler kalır.
    pub fn minimal(&mut self, f: Id) -> Id {
        if f <= BIR {
            return f;
        }
        if let Some(&r) = self.onbellek.get(&(OP_MINIMAL, f, 0)) {
            return r;
        }
        let lo = self.minimal(self.lo(f));
        let hi0 = self.minimal(self.hi(f));
        let hi = self.ustsil(hi0, lo);
        let r = self.mk(self.degisken(f), hi, lo);
        self.onbellek.insert((OP_MINIMAL, f, 0), r);
        r
    }

    /// F'den, G'deki bir kümenin üst kümesi olan kümeleri siler (nonsuperset).
    pub fn ustsil(&mut self, f: Id, g: Id) -> Id {
        if g == BOS {
            return f;
        }
        if f == BOS || f == g || g == BIR {
            return BOS;
        }
        if let Some(&r) = self.onbellek.get(&(OP_USTSIL, f, g)) {
            return r;
        }
        let (fv, gv) = (self.degisken(f), self.degisken(g));
        let r = if fv < gv {
            let hi = self.ustsil(self.hi(f), g);
            let lo = self.ustsil(self.lo(f), g);
            self.mk(fv, hi, lo)
        } else if gv < fv {
            self.ustsil(f, self.lo(g))
        } else {
            let (g1, g0) = (self.hi(g), self.lo(g));
            let a = self.ustsil(self.hi(f), g0);
            let hi = self.ustsil(a, g1);
            let lo = self.ustsil(self.lo(f), g0);
            self.mk(fv, hi, lo)
        };
        self.onbellek.insert((OP_USTSIL, f, g), r);
        r
    }

    /// Hem 2r hem 2r+1 içeren (yani x ∨ ¬x barındıran) kümeleri siler.
    pub fn totsil(&mut self, f: Id) -> Id {
        if f <= BIR {
            return f;
        }
        if let Some(&r) = self.onbellek.get(&(OP_TOTSIL, f, 0)) {
            return r;
        }
        let v = self.degisken(f);
        let mut hi = self.totsil(self.hi(f));
        if v % 2 == 0 {
            hi = self.disla(hi, v + 1);
        }
        let lo = self.totsil(self.lo(f));
        let r = self.mk(v, hi, lo);
        self.onbellek.insert((OP_TOTSIL, f, 0), r);
        r
    }

    /// Ailede boş küme (boş klauz) var mı?
    pub fn bos_icerir(&self, mut f: Id) -> bool {
        while f > BIR {
            f = self.lo(f);
        }
        f == BIR
    }

    fn erisilebilir(&mut self, f: Id) -> Vec<Id> {
        if self.isaret.len() < self.d.len() {
            self.isaret.resize(self.d.len(), 0);
        }
        self.damga = self.damga.wrapping_add(1);
        if self.damga == 0 {
            self.isaret.iter_mut().for_each(|x| *x = 0);
            self.damga = 1;
        }
        let mut cikti = Vec::new();
        let mut yigin = vec![f];
        while let Some(n) = yigin.pop() {
            if n <= BIR || self.isaret[n as usize] == self.damga {
                continue;
            }
            self.isaret[n as usize] = self.damga;
            cikti.push(n);
            yigin.push(self.hi(n));
            yigin.push(self.lo(n));
        }
        cikti
    }

    /// Köke bağlı iç düğüm sayısı.
    pub fn boyut(&mut self, f: Id) -> usize {
        self.erisilebilir(f).len()
    }

    /// Ailedeki küme sayısı.
    pub fn say(&mut self, f: Id) -> f64 {
        let mut dugumler = self.erisilebilir(f);
        dugumler.sort_unstable();
        let mut s: Harita<Id, f64> = Harita::default();
        s.insert(BOS, 0.0);
        s.insert(BIR, 1.0);
        for n in dugumler {
            let x = s[&self.hi(n)] + s[&self.lo(n)];
            s.insert(n, x);
        }
        s[&f]
    }

    /// Her değişkenin kaç kümede geçtiği (tek geçişte).
    /// Çocuk numaraları ebeveynden her zaman küçük olduğu için numara sırası
    /// bir topolojik sıradır.
    pub fn gecis_sayilari(&mut self, f: Id) -> Harita<u32, f64> {
        let mut dugumler = self.erisilebilir(f);
        dugumler.sort_unstable();
        let mut sayi: Harita<Id, f64> = Harita::default();
        sayi.insert(BOS, 0.0);
        sayi.insert(BIR, 1.0);
        for &n in &dugumler {
            let x = sayi[&self.hi(n)] + sayi[&self.lo(n)];
            sayi.insert(n, x);
        }
        let mut yol: Harita<Id, f64> = Harita::default();
        yol.insert(f, 1.0);
        let mut gecis: Harita<u32, f64> = Harita::default();
        for &n in dugumler.iter().rev() {
            let p = *yol.get(&n).unwrap_or(&0.0);
            *gecis.entry(self.degisken(n)).or_insert(0.0) += p * sayi[&self.hi(n)];
            *yol.entry(self.hi(n)).or_insert(0.0) += p;
            *yol.entry(self.lo(n)).or_insert(0.0) += p;
        }
        gecis
    }

    /// Ailedeki tüm kümeler (yalnızca testler ve küçük örnekler için).
    pub fn kumeler(&self, f: Id) -> Vec<Vec<u32>> {
        let mut cikti = Vec::new();
        let mut yol = Vec::new();
        self.kumeler_ic(f, &mut yol, &mut cikti);
        cikti
    }

    fn kumeler_ic(&self, f: Id, yol: &mut Vec<u32>, cikti: &mut Vec<Vec<u32>>) {
        if f == BOS {
            return;
        }
        if f == BIR {
            cikti.push(yol.clone());
            return;
        }
        yol.push(self.degisken(f));
        self.kumeler_ic(self.hi(f), yol, cikti);
        yol.pop();
        self.kumeler_ic(self.lo(f), yol, cikti);
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::collections::BTreeSet;

    type Aile = BTreeSet<u32>; // her küme 8 bitlik maske

    fn rastgele(tohum: &mut u64) -> u64 {
        *tohum = tohum.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = *tohum;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    fn rastgele_aile(t: &mut u64) -> Aile {
        let n = rastgele(t) % 12;
        (0..n).map(|_| (rastgele(t) % 256) as u32).collect()
    }

    fn kur(z: &mut Zdd, a: &Aile) -> Id {
        let mut f = BOS;
        for &m in a {
            let e: Vec<u32> = (0..8).filter(|i| m >> i & 1 == 1).collect();
            let k = z.kume(&e);
            f = z.birlesim(f, k);
        }
        f
    }

    fn oku(z: &Zdd, f: Id) -> Aile {
        z.kumeler(f)
            .into_iter()
            .map(|k| k.iter().fold(0u32, |m, &i| m | 1 << i))
            .collect()
    }

    #[test]
    fn islemler_kaba_kuvvetle_ayni() {
        let mut t = 7u64;
        for _ in 0..400 {
            let mut z = Zdd::new(1 << 22);
            let (a, b) = (rastgele_aile(&mut t), rastgele_aile(&mut t));
            let (f, g) = (kur(&mut z, &a), kur(&mut z, &b));
            assert_eq!(oku(&z, f), a);

            let r = z.birlesim(f, g);
            assert_eq!(oku(&z, r), a.union(&b).cloned().collect());

            let r = z.carpim(f, g);
            let bek: Aile = a.iter().flat_map(|x| b.iter().map(move |y| x | y)).collect();
            assert_eq!(oku(&z, r), bek);

            // minimal ve totolojisiz girdilerle kapsamasız işlemler
            let ta = z.totsil(f);
            let fm = z.minimal(ta);
            let tb = z.totsil(g);
            let gm = z.minimal(tb);
            let (am, bm) = (oku(&z, fm), oku(&z, gm));
            let minimal = |x: &Aile| -> Aile {
                x.iter()
                    .filter(|&&s| !x.iter().any(|&y| y != s && y & s == y))
                    .cloned()
                    .collect()
            };
            let totsuz = |m: u32| (0..4).all(|i| (m >> (2 * i)) & 3 != 3);
            let r = z.birlesim_min(fm, gm);
            assert_eq!(oku(&z, r), minimal(&am.union(&bm).cloned().collect()));
            let r = z.carpim_min(fm, gm);
            let cp: Aile = am
                .iter()
                .flat_map(|x| bm.iter().map(move |y| x | y))
                .filter(|&m| totsuz(m))
                .collect();
            assert_eq!(oku(&z, r), minimal(&cp));
            let mut kok = [fm, gm, r];
            z.topla(&mut kok);
            assert_eq!(oku(&z, kok[0]), am);
            assert_eq!(oku(&z, kok[1]), bm);
            assert_eq!(oku(&z, kok[2]), minimal(&cp));
            let (f, g) = (kur(&mut z, &a), kur(&mut z, &b));

            let r = z.minimal(f);
            let bek: Aile = a
                .iter()
                .filter(|&&x| !a.iter().any(|&y| y != x && y & x == y))
                .cloned()
                .collect();
            assert_eq!(oku(&z, r), bek);

            let r = z.ustsil(f, g);
            let bek: Aile = a
                .iter()
                .filter(|&&x| !b.iter().any(|&y| y & x == y))
                .cloned()
                .collect();
            assert_eq!(oku(&z, r), bek);

            let r = z.totsil(f);
            let bek: Aile = a
                .iter()
                .filter(|&&x| (0..4).all(|i| (x >> (2 * i)) & 3 != 3))
                .cloned()
                .collect();
            assert_eq!(oku(&z, r), bek);

            let v = (rastgele(&mut t) % 8) as u32;
            let r = z.disla(f, v);
            let bek: Aile = a.iter().filter(|&&x| x >> v & 1 == 0).cloned().collect();
            assert_eq!(oku(&z, r), bek);
            let r = z.icer(f, v);
            let bek: Aile = a
                .iter()
                .filter(|&&x| x >> v & 1 == 1)
                .map(|x| x & !(1 << v))
                .collect();
            assert_eq!(oku(&z, r), bek);

            assert_eq!(z.say(f) as usize, a.len());
            assert_eq!(z.bos_icerir(f), a.contains(&0));
            let gec = z.gecis_sayilari(f);
            for i in 0..8u32 {
                let bek = a.iter().filter(|&&x| x >> i & 1 == 1).count();
                assert_eq!(*gec.get(&i).unwrap_or(&0.0) as usize, bek);
            }
        }
    }
}
