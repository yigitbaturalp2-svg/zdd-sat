//! ZDD üzerinde Davis-Putnam değişken elemesi (Chatalic ve Simon'un ZRes yöntemi).
//!
//! Klauz kümesi tek bir ZDD'dir. x değişkeni için ZDD değişkenleri 2r (x) ve
//! 2r+1 (¬x)'tir; r, x'in literal sırasındaki yeridir. x'i elemek:
//!   F = x·F1 ∪ ¬x·F2 ∪ F0  →  F' = minimal(F0 ∪ totsil(F1 ⊗ F2))
//! Sonuçta boş klauz çıkarsa formül UNSAT, klauz kalmazsa SAT'tır.

use crate::cnf::{Cnf, Rastgele};
use crate::zdd::{BIR, BOS, Id, Zdd};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eleme {
    /// Literal sırasında baştan sona (ZRes'in kullandığı sıra).
    Sirali,
    /// Literal sırasında sondan başa.
    Ters,
    /// Her adımda p·q − p − q değeri en küçük değişken (p, q: x ve ¬x geçişleri).
    MinDerece,
    /// Dosyadaki değişken numarası sırası (literal sırasından bağımsız).
    Girdi,
    /// Formülün devrik (sütun öncelikli) sırası; literal sırasından bağımsız.
    Devrik,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LitSira {
    /// Dosyadaki değişken numarası sırası.
    Girdi,
    /// Sabit tohumla karıştırılmış sıra.
    Rastgele,
    /// Değişken komşuluk grafında Cuthill-McKee türü genişlik öncelikli sıra.
    Bfs,
    /// Formülün devrik (sütun öncelikli) sırası.
    Devrik,
}

impl Eleme {
    pub fn coz(s: &str) -> Option<Self> {
        Some(match s {
            "sirali" => Eleme::Sirali,
            "ters" => Eleme::Ters,
            "minderece" => Eleme::MinDerece,
            "girdi" => Eleme::Girdi,
            "devrik" => Eleme::Devrik,
            _ => return None,
        })
    }
}

impl LitSira {
    pub fn coz(s: &str) -> Option<Self> {
        Some(match s {
            "girdi" => LitSira::Girdi,
            "rastgele" => LitSira::Rastgele,
            "bfs" => LitSira::Bfs,
            "devrik" => LitSira::Devrik,
            _ => return None,
        })
    }
}

pub struct Sonuc {
    pub sat: bool,
    pub adim: usize,
    /// Herhangi bir adımdaki en büyük klauz kümesi ZDD'sinin düğüm sayısı.
    pub tepe_dugum: usize,
    /// Herhangi bir adımdaki en büyük klauz sayısı (ZDD'nin temsil ettiği).
    pub tepe_klauz: f64,
    /// Oluşturulan toplam düğüm sayısı.
    pub toplam_dugum: usize,
}

/// Değişken -> literal sırasındaki yeri (0 tabanlı). Dizin 0 kullanılmaz.
pub fn literal_sirasi(cnf: &Cnf, s: LitSira) -> Vec<u32> {
    let n = cnf.degisken;
    let dizi: Vec<usize> = match s {
        LitSira::Girdi => (1..=n).collect(),
        LitSira::Rastgele => {
            let mut v: Vec<usize> = (1..=n).collect();
            Rastgele::new(12345).karistir(&mut v);
            v
        }
        LitSira::Bfs => bfs_sirasi(cnf),
        LitSira::Devrik => devrik_veya_girdi(cnf),
    };
    let mut yer = vec![0u32; n + 1];
    for (r, &x) in dizi.iter().enumerate() {
        yer[x] = r as u32;
    }
    yer
}

fn devrik_veya_girdi(cnf: &Cnf) -> Vec<usize> {
    match &cnf.devrik {
        Some(d) if d.len() == cnf.degisken => d.clone(),
        _ => (1..=cnf.degisken).collect(),
    }
}

fn bfs_sirasi(cnf: &Cnf) -> Vec<usize> {
    let n = cnf.degisken;
    let mut komsu = vec![Vec::new(); n + 1];
    for k in &cnf.klauzlar {
        for &a in k {
            for &b in k {
                let (a, b) = (a.unsigned_abs() as usize, b.unsigned_abs() as usize);
                if a != b {
                    komsu[a].push(b);
                }
            }
        }
    }
    for k in komsu.iter_mut() {
        k.sort_unstable();
        k.dedup();
    }
    let mut gorulen = vec![false; n + 1];
    let mut sira = Vec::with_capacity(n);
    let mut adaylar: Vec<usize> = (1..=n).collect();
    adaylar.sort_by_key(|&x| (komsu[x].len(), x));
    for &bas in &adaylar {
        if gorulen[bas] {
            continue;
        }
        gorulen[bas] = true;
        let mut kuyruk = VecDeque::from([bas]);
        while let Some(x) = kuyruk.pop_front() {
            sira.push(x);
            let mut k: Vec<usize> = komsu[x].iter().cloned().filter(|&y| !gorulen[y]).collect();
            k.sort_by_key(|&y| (komsu[y].len(), y));
            for y in k {
                gorulen[y] = true;
                kuyruk.push_back(y);
            }
        }
    }
    sira
}

pub fn zdd_coz(cnf: &Cnf, eleme: Eleme, sira: LitSira, sinir: usize, ayrinti: bool) -> Sonuc {
    let yer = literal_sirasi(cnf, sira);
    let mut z = Zdd::new(sinir);
    // Klauzları dengeli ikili ağaç biçiminde birleştir: tek tek eklemek her
    // seferinde uzun bir yolu yeniden kurar ve tabloyu ölü düğümle doldurur.
    let mut katman: Vec<Id> = cnf
        .klauzlar
        .iter()
        .map(|k| {
            let e: Vec<u32> = k
                .iter()
                .map(|&l| 2 * yer[l.unsigned_abs() as usize] + (l < 0) as u32)
                .collect();
            z.kume(&e)
        })
        .collect();
    while katman.len() > 1 {
        let mut sonraki = Vec::with_capacity(katman.len() / 2 + 1);
        for c in katman.chunks(2) {
            sonraki.push(if c.len() == 2 { z.birlesim(c[0], c[1]) } else { c[0] });
        }
        z.onbellek_temizle();
        if z.tablo_boyu() > sinir / 2 {
            z.topla(&mut sonraki);
        }
        katman = sonraki;
    }
    let mut f = katman.first().copied().unwrap_or(BOS);
    f = z.totsil(f);
    f = z.minimal(f);
    {
        let mut k = [f];
        z.topla(&mut k);
        f = k[0];
    }

    // Sabit eleme sırası (Girdi / Devrik) için sıra yerleri listesi
    let liste: Vec<u32> = match eleme {
        Eleme::Girdi => (1..=cnf.degisken).map(|x| yer[x]).collect(),
        Eleme::Devrik => devrik_veya_girdi(cnf).into_iter().map(|x| yer[x]).collect(),
        _ => Vec::new(),
    };
    let mut imlec = 0usize;
    let mut adim = 0;
    let mut son_canli = z.tablo_boyu();
    let mut tepe_dugum = z.boyut(f);
    let mut tepe_klauz = z.say(f);
    loop {
        if f == BOS {
            return Sonuc { sat: true, adim, tepe_dugum, tepe_klauz, toplam_dugum: z.toplam_dugum() };
        }
        if f == BIR || z.bos_icerir(f) {
            return Sonuc { sat: false, adim, tepe_dugum, tepe_klauz, toplam_dugum: z.toplam_dugum() };
        }
        let gecis = z.gecis_sayilari(f);
        let mut canli: Vec<u32> = gecis.keys().map(|v| v / 2).collect();
        canli.sort_unstable();
        canli.dedup();
        let p = |r: u32| *gecis.get(&(2 * r)).unwrap_or(&0.0);
        let q = |r: u32| *gecis.get(&(2 * r + 1)).unwrap_or(&0.0);
        let r = match eleme {
            Eleme::Sirali => canli[0],
            Eleme::Ters => *canli.last().unwrap(),
            Eleme::Girdi | Eleme::Devrik => {
                while canli.binary_search(&liste[imlec]).is_err() {
                    imlec += 1;
                }
                liste[imlec]
            }
            Eleme::MinDerece => *canli
                .iter()
                .min_by(|&&a, &&b| {
                    let sa = p(a) * q(a) - p(a) - q(a);
                    let sb = p(b) * q(b) - p(b) - q(b);
                    sa.partial_cmp(&sb).unwrap().then(a.cmp(&b))
                })
                .unwrap(),
        };
        let (pv, nv) = (2 * r, 2 * r + 1);
        let f1 = z.icer(f, pv);
        let geri = z.disla(f, pv);
        let f2 = z.icer(geri, nv);
        let f0 = z.disla(geri, nv);
        f = if f1 == BOS || f2 == BOS {
            f0 // saf literal: o klauzlar atılır
        } else {
            let c = z.carpim_min(f1, f2);
            z.birlesim_min(f0, c)
        };
        z.onbellek_temizle();
        if z.tablo_boyu() > 4 * son_canli + (1 << 20) {
            let mut k = [f];
            z.topla(&mut k);
            f = k[0];
            son_canli = z.tablo_boyu();
        }
        adim += 1;
        let b = z.boyut(f);
        tepe_dugum = tepe_dugum.max(b);
        let s = z.say(f);
        tepe_klauz = tepe_klauz.max(s);
        if ayrinti {
            eprintln!("c adım {adim}: sıra yeri {r} elendi, {b} düğüm, {s} klauz");
        }
    }
}
