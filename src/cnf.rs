//! CNF formülleri: DIMACS okuma/yazma ve deneylerde kullanılan formül aileleri.

pub struct Cnf {
    pub degisken: usize,
    pub klauzlar: Vec<Vec<i32>>,
    /// Formülün doğal iki boyutlu yerleşimi varsa değişkenlerin devrik (sütun
    /// öncelikli) sırası. DIMACS'ta `c devrik ...` satırı olarak saklanır.
    pub devrik: Option<Vec<usize>>,
}

impl Cnf {
    pub fn dimacs(&self) -> String {
        let mut s = String::new();
        if let Some(d) = &self.devrik {
            s.push_str("c devrik");
            for x in d {
                s.push_str(&format!(" {x}"));
            }
            s.push('\n');
        }
        s.push_str(&format!("p cnf {} {}\n", self.degisken, self.klauzlar.len()));
        for k in &self.klauzlar {
            for l in k {
                s.push_str(&l.to_string());
                s.push(' ');
            }
            s.push_str("0\n");
        }
        s
    }

    pub fn oku(metin: &str) -> Result<Cnf, String> {
        let mut degisken = 0usize;
        let mut klauzlar = Vec::new();
        let mut k = Vec::new();
        let mut devrik = None;
        for satir in metin.lines() {
            let satir = satir.trim();
            if let Some(d) = satir.strip_prefix("c devrik") {
                devrik = Some(d.split_whitespace().filter_map(|t| t.parse().ok()).collect());
                continue;
            }
            if satir.is_empty() || satir.starts_with('c') || satir.starts_with('%') {
                continue;
            }
            if satir.starts_with('p') {
                let p: Vec<&str> = satir.split_whitespace().collect();
                if p.len() < 4 || p[1] != "cnf" {
                    return Err(format!("geçersiz başlık: {satir}"));
                }
                degisken = p[2].parse().map_err(|_| "değişken sayısı okunamadı")?;
                continue;
            }
            for t in satir.split_whitespace() {
                let l: i32 = t.parse().map_err(|_| format!("geçersiz literal: {t}"))?;
                if l == 0 {
                    klauzlar.push(std::mem::take(&mut k));
                } else {
                    degisken = degisken.max(l.unsigned_abs() as usize);
                    k.push(l);
                }
            }
        }
        if !k.is_empty() {
            klauzlar.push(k);
        }
        Ok(Cnf { degisken, klauzlar, devrik })
    }
}

/// splitmix64
pub struct Rastgele(u64);

impl Rastgele {
    pub fn new(tohum: u64) -> Self {
        Rastgele(tohum)
    }
    pub fn sonraki(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn alt(&mut self, n: usize) -> usize {
        (self.sonraki() % n as u64) as usize
    }
    pub fn karistir<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.alt(i + 1);
            v.swap(i, j);
        }
    }
}

pub const AILELER: [&str; 5] = ["guvercin", "urquhart", "satranc", "izgara", "rastgele"];

pub fn uret(aile: &str, n: usize, tohum: u64) -> Result<Cnf, String> {
    match aile {
        "guvercin" => Ok(guvercin(n)),
        "urquhart" => Ok(urquhart(n, tohum)),
        "satranc" => Ok(satranc(n)),
        "izgara" => Ok(izgara(4, n)),
        "rastgele" => Ok(rastgele_3sat(n, tohum)),
        _ => Err(format!("bilinmeyen aile: {aile} (seçenekler: {})", AILELER.join(", "))),
    }
}

/// Güvercin yuvası: n+1 güvercin, n yuva. Her zaman UNSAT.
pub fn guvercin(n: usize) -> Cnf {
    let p = |i: usize, j: usize| (i * n + j + 1) as i32;
    let mut k = Vec::new();
    for i in 0..=n {
        k.push((0..n).map(|j| p(i, j)).collect());
    }
    for j in 0..n {
        for a in 0..=n {
            for b in a + 1..=n {
                k.push(vec![-p(a, j), -p(b, j)]);
            }
        }
    }
    // devrik: yuva öncelikli (sütun) sıra
    let devrik = (0..n).flat_map(|j| (0..=n).map(move |i| i * n + j + 1)).collect();
    Cnf { degisken: (n + 1) * n, klauzlar: k, devrik: Some(devrik) }
}

/// Bir grafın Tseitin formülü: her kenar bir değişken, her köşede bağlı kenarların
/// XOR'u köşenin yüküne eşit. Toplam yük tek ise formül UNSAT'tır.
fn tseitin(kose: usize, kenarlar: &[(usize, usize)], yuk: &[bool]) -> Cnf {
    let mut bagli = vec![Vec::new(); kose];
    for (e, &(a, b)) in kenarlar.iter().enumerate() {
        bagli[a].push(e as i32 + 1);
        bagli[b].push(e as i32 + 1);
    }
    let mut k = Vec::new();
    for v in 0..kose {
        let e = &bagli[v];
        let d = e.len();
        for m in 0u32..(1 << d) {
            // m: hangi kenarların 1 olduğu. Parite yanlışsa bu atamayı yasakla.
            if (m.count_ones() % 2 == 1) != yuk[v] {
                k.push(
                    (0..d)
                        .map(|i| if m >> i & 1 == 1 { -e[i] } else { e[i] })
                        .collect(),
                );
            }
        }
    }
    Cnf { degisken: kenarlar.len(), klauzlar: k, devrik: None }
}

/// Rastgele 3-düzenli grafta Tseitin (Urquhart türü). n çift olmalı.
pub fn urquhart(n: usize, tohum: u64) -> Cnf {
    let n = n + n % 2;
    let mut r = Rastgele::new(tohum.wrapping_mul(1000003) ^ n as u64);
    let kenarlar = loop {
        let mut ucl: Vec<usize> = (0..n).flat_map(|v| [v, v, v]).collect();
        r.karistir(&mut ucl);
        let mut ke: Vec<(usize, usize)> = ucl
            .chunks(2)
            .map(|c| (c[0].min(c[1]), c[0].max(c[1])))
            .collect();
        let basit = ke.iter().all(|&(a, b)| a != b) && {
            let mut s = ke.clone();
            s.sort();
            s.windows(2).all(|w| w[0] != w[1])
        };
        if basit {
            ke.sort();
            break ke;
        }
    };
    let mut yuk = vec![false; n];
    yuk[0] = true;
    tseitin(n, &kenarlar, &yuk)
}

/// w x n ızgarada Tseitin. Genişlik sabit olduğu için ağaç genişliği küçüktür.
pub fn izgara(w: usize, n: usize) -> Cnf {
    let id = |x: usize, y: usize| y * w + x;
    let mut kenarlar = Vec::new();
    for y in 0..n {
        for x in 0..w {
            if x + 1 < w {
                kenarlar.push((id(x, y), id(x + 1, y)));
            }
            if y + 1 < n {
                kenarlar.push((id(x, y), id(x, y + 1)));
            }
        }
    }
    let mut yuk = vec![false; w * n];
    yuk[0] = true;
    let mut c = tseitin(w * n, &kenarlar, &yuk);
    c.devrik = Some(devrik_sira(&kenarlar, w));
    c
}

/// Kesik satranç tahtası: n x n tahtadan karşı köşeler çıkarılır, kalan kareler
/// dominolarla tam döşenmeye çalışılır. n çift ise UNSAT.
pub fn satranc(n: usize) -> Cnf {
    let var_mi = |x: usize, y: usize| !((x == 0 && y == 0) || (x == n - 1 && y == n - 1));
    let mut kenarlar = Vec::new();
    for y in 0..n {
        for x in 0..n {
            if !var_mi(x, y) {
                continue;
            }
            if x + 1 < n && var_mi(x + 1, y) {
                kenarlar.push((y * n + x, y * n + x + 1));
            }
            if y + 1 < n && var_mi(x, y + 1) {
                kenarlar.push((y * n + x, (y + 1) * n + x));
            }
        }
    }
    let mut bagli = vec![Vec::new(); n * n];
    for (e, &(a, b)) in kenarlar.iter().enumerate() {
        bagli[a].push(e as i32 + 1);
        bagli[b].push(e as i32 + 1);
    }
    let mut k = Vec::new();
    for e in bagli.iter().filter(|e| !e.is_empty()) {
        k.push(e.clone());
        for i in 0..e.len() {
            for j in i + 1..e.len() {
                k.push(vec![-e[i], -e[j]]);
            }
        }
    }
    Cnf { degisken: kenarlar.len(), klauzlar: k, devrik: Some(devrik_sira(&kenarlar, n)) }
}

/// Kenar değişkenlerini (satır öncelikli numaralı) sütun öncelikli sıraya dizer.
fn devrik_sira(kenarlar: &[(usize, usize)], w: usize) -> Vec<usize> {
    let mut e: Vec<usize> = (0..kenarlar.len()).collect();
    e.sort_by_key(|&i| {
        let (a, b) = kenarlar[i];
        (a % w, a / w, b - a)
    });
    e.into_iter().map(|i| i + 1).collect()
}

/// Eşik oranında (m = 4.26 n) rastgele 3-SAT. SAT da olabilir UNSAT da.
pub fn rastgele_3sat(n: usize, tohum: u64) -> Cnf {
    let mut r = Rastgele::new(tohum.wrapping_mul(7919) ^ (n as u64) << 20);
    let m = (4.26 * n as f64).round() as usize;
    let mut k = Vec::with_capacity(m);
    for _ in 0..m {
        let mut v: Vec<i32> = Vec::new();
        while v.len() < 3 {
            let x = r.alt(n) as i32 + 1;
            if !v.contains(&x) {
                v.push(x);
            }
        }
        k.push(v.into_iter().map(|x| if r.sonraki() & 1 == 1 { -x } else { x }).collect());
    }
    Cnf { degisken: n, klauzlar: k, devrik: None }
}
