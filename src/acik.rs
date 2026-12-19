//! Karşılaştırma için: klauzları tek tek (açık liste olarak) tutan Davis-Putnam.
//! ZDD çözücüsüyle aynı eleme kuralını ve aynı sezgiyi kullanır; fark yalnızca
//! klauz kümesinin nasıl saklandığıdır.

use crate::cnf::Cnf;
use std::collections::{HashMap, HashSet};

pub struct DpSonuc {
    pub sat: bool,
    pub adim: usize,
    pub tepe_klauz: usize,
}

fn normal(k: &[i32]) -> Option<Vec<i32>> {
    let mut v = k.to_vec();
    v.sort_unstable();
    v.dedup();
    let s: HashSet<i32> = v.iter().cloned().collect();
    if v.iter().any(|l| s.contains(&-l)) { None } else { Some(v) }
}

fn alt_kume(a: &[i32], b: &[i32]) -> bool {
    // ikisi de sıralı
    let mut j = 0;
    for &x in a {
        while j < b.len() && b[j] < x {
            j += 1;
        }
        if j == b.len() || b[j] != x {
            return false;
        }
        j += 1;
    }
    true
}

/// Kapsanan klauzları siler.
fn sadelestir(mut v: Vec<Vec<i32>>) -> Vec<Vec<i32>> {
    v.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    v.dedup();
    let mut tut: Vec<Vec<i32>> = Vec::new();
    let mut gecis: HashMap<i32, Vec<usize>> = HashMap::new();
    for c in v {
        let kapsandi = c.iter().any(|l| {
            gecis
                .get(l)
                .is_some_and(|ks| ks.iter().any(|&i| alt_kume(&tut[i], &c)))
        });
        if kapsandi {
            continue;
        }
        if c.is_empty() {
            return vec![c];
        }
        let i = tut.len();
        for &l in &c {
            gecis.entry(l).or_default().push(i);
        }
        tut.push(c);
    }
    tut
}

pub fn dp_coz(cnf: &Cnf, sinir: usize) -> DpSonuc {
    let mut f = sadelestir(cnf.klauzlar.iter().filter_map(|k| normal(k)).collect());
    let mut adim = 0;
    let mut tepe = f.len();
    loop {
        if f.is_empty() {
            return DpSonuc { sat: true, adim, tepe_klauz: tepe };
        }
        if f.iter().any(|k| k.is_empty()) {
            return DpSonuc { sat: false, adim, tepe_klauz: tepe };
        }
        let mut sayi: HashMap<i32, f64> = HashMap::new();
        for k in &f {
            for &l in k {
                *sayi.entry(l).or_insert(0.0) += 1.0;
            }
        }
        let mut degiskenler: Vec<i32> = sayi.keys().map(|l| l.abs()).collect();
        degiskenler.sort_unstable();
        degiskenler.dedup();
        let skor = |x: i32| {
            let p = *sayi.get(&x).unwrap_or(&0.0);
            let q = *sayi.get(&-x).unwrap_or(&0.0);
            p * q - p - q
        };
        let x = *degiskenler
            .iter()
            .min_by(|&&a, &&b| skor(a).partial_cmp(&skor(b)).unwrap().then(a.cmp(&b)))
            .unwrap();
        let (mut poz, mut neg, mut kalan) = (Vec::new(), Vec::new(), Vec::new());
        for k in f {
            if k.contains(&x) {
                poz.push(k);
            } else if k.contains(&-x) {
                neg.push(k);
            } else {
                kalan.push(k);
            }
        }
        for a in &poz {
            for b in &neg {
                let r: Vec<i32> = a
                    .iter()
                    .chain(b.iter())
                    .cloned()
                    .filter(|&l| l != x && l != -x)
                    .collect();
                if let Some(r) = normal(&r) {
                    kalan.push(r);
                    if kalan.len() > sinir {
                        eprintln!("c klauz sınırı aşıldı ({sinir})");
                        std::process::exit(3);
                    }
                }
            }
        }
        f = sadelestir(kalan);
        adim += 1;
        tepe = tepe.max(f.len());
    }
}

/// Kaba kuvvet (yalnızca testlerde, küçük formüllerde).
pub fn kaba_kuvvet(cnf: &Cnf) -> bool {
    let n = cnf.degisken;
    assert!(n <= 20);
    (0u32..(1 << n)).any(|a| {
        cnf.klauzlar.iter().all(|k| {
            k.iter().any(|&l| {
                let deger = a >> (l.unsigned_abs() - 1) & 1 == 1;
                if l > 0 { deger } else { !deger }
            })
        })
    })
}
