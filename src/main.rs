mod acik;
mod cnf;
mod coz;
mod zdd;

use cnf::Cnf;
use coz::{Eleme, LitSira};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const YARDIM: &str = "\
zddsat: ZDD ile klauz kümesi tutan Davis-Putnam (ZRes) SAT çözücüsü

Kullanım:
  zddsat uret <aile> <boyut> [tohum]        DIMACS CNF üretir (stdout)
      aileler: guvercin, urquhart, satranc, izgara, rastgele
  zddsat coz <dosya.cnf | -> [seçenekler]   formülü çözer
      --yontem zdd|dp          (varsayılan zdd; dp = açık klauz listeli DP)
      --eleme sirali|ters|minderece   (varsayılan minderece)
      --sira girdi|rastgele|bfs       (varsayılan bfs)
      --sinir N                düğüm/klauz sınırı (varsayılan 16000000)
      -v                       her eleme adımını yaz
  zddsat deney [--sure S] [--cikti dosya.csv] [--aile a,b] [--cdcl betik.py --python yol]
                                            tüm deney tablosunu çalıştırır
  zddsat tablo <sonuclar.csv>               Markdown özet tablo üretir

Çıkış kodu: 10 SAT, 20 UNSAT, 3 sınır aşıldı.";

fn main() {
    // Özyinelemeli ZDD işlemleri için geniş yığın
    let is = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(calistir)
        .unwrap();
    let kod = is.join().unwrap_or(1);
    std::process::exit(kod);
}

fn arg_al(args: &[String], ad: &str) -> Option<String> {
    args.iter().position(|a| a == ad).and_then(|i| args.get(i + 1)).cloned()
}

fn calistir() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("uret") => {
            let (Some(aile), Some(n)) = (args.get(1), args.get(2).and_then(|s| s.parse().ok())) else {
                eprintln!("{YARDIM}");
                return 64;
            };
            let tohum = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
            match cnf::uret(aile, n, tohum) {
                Ok(c) => {
                    print!("c {aile} {n} (tohum {tohum})\n{}", c.dimacs());
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    64
                }
            }
        }
        Some("coz") => coz_komutu(&args[1..]),
        Some("deney") => deney(&args[1..]),
        Some("tablo") => {
            let Some(yol) = args.get(1) else {
                eprintln!("{YARDIM}");
                return 64;
            };
            match std::fs::read_to_string(yol) {
                Ok(m) => {
                    print!("{}", tablo(&m));
                    0
                }
                Err(e) => {
                    eprintln!("{yol}: {e}");
                    1
                }
            }
        }
        _ => {
            println!("{YARDIM}");
            if args.is_empty() { 0 } else { 64 }
        }
    }
}

fn coz_komutu(args: &[String]) -> i32 {
    let Some(dosya) = args.first() else {
        eprintln!("{YARDIM}");
        return 64;
    };
    let metin = if dosya == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).ok();
        s
    } else {
        match std::fs::read_to_string(dosya) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{dosya}: {e}");
                return 1;
            }
        }
    };
    let cnf = match Cnf::oku(&metin) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let yontem = arg_al(args, "--yontem").unwrap_or("zdd".into());
    let Some(eleme) = Eleme::coz(&arg_al(args, "--eleme").unwrap_or("minderece".into())) else {
        eprintln!("geçersiz --eleme");
        return 64;
    };
    let Some(sira) = LitSira::coz(&arg_al(args, "--sira").unwrap_or("bfs".into())) else {
        eprintln!("geçersiz --sira");
        return 64;
    };
    let sinir = arg_al(args, "--sinir").and_then(|s| s.parse().ok()).unwrap_or(16_000_000);
    let ayrinti = args.iter().any(|a| a == "-v");

    let bas = Instant::now();
    let (sat, adim, tepe_dugum, tepe_klauz, toplam) = match yontem.as_str() {
        "zdd" => {
            let s = coz::zdd_coz(&cnf, eleme, sira, sinir, ayrinti);
            (s.sat, s.adim, s.tepe_dugum, s.tepe_klauz, s.toplam_dugum)
        }
        "dp" => {
            let s = acik::dp_coz(&cnf, sinir);
            (s.sat, s.adim, 0, s.tepe_klauz as f64, 0)
        }
        _ => {
            eprintln!("geçersiz --yontem");
            return 64;
        }
    };
    let ms = bas.elapsed().as_secs_f64() * 1000.0;
    println!("s {}", if sat { "SATISFIABLE" } else { "UNSATISFIABLE" });
    println!(
        "SONUC durum={} sure_ms={ms:.1} adim={adim} tepe_dugum={tepe_dugum} tepe_klauz={tepe_klauz:.0} toplam_dugum={toplam}",
        if sat { "SAT" } else { "UNSAT" }
    );
    if sat { 10 } else { 20 }
}

// ---------------------------------------------------------------- deney

fn boyutlar(aile: &str) -> Vec<usize> {
    match aile {
        "guvercin" => vec![4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40],
        "urquhart" => vec![20, 40, 80, 160, 320, 640, 1280],
        "satranc" => vec![4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28, 32],
        "izgara" => vec![8, 16, 32, 64, 128, 256, 512, 1024],
        "rastgele" => vec![20, 25, 30, 35, 40, 45, 50, 60, 70],
        _ => vec![],
    }
}

struct Kosu {
    durum: String,
    sure_ms: f64,
    adim: String,
    tepe_dugum: String,
    tepe_klauz: String,
}

fn kos(komut: &mut Command, sure: Duration) -> Kosu {
    let bas = Instant::now();
    let mut cocuk = komut
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("alt süreç başlatılamadı");
    loop {
        match cocuk.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if bas.elapsed() > sure => {
                let _ = cocuk.kill();
                let _ = cocuk.wait();
                return Kosu {
                    durum: "ZAMAN".into(),
                    sure_ms: sure.as_secs_f64() * 1000.0,
                    adim: String::new(),
                    tepe_dugum: String::new(),
                    tepe_klauz: String::new(),
                };
            }
            _ => std::thread::sleep(Duration::from_millis(3)),
        }
    }
    let cikti = cocuk.wait_with_output().unwrap();
    let metin = String::from_utf8_lossy(&cikti.stdout);
    let mut alanlar: BTreeMap<String, String> = BTreeMap::new();
    if let Some(satir) = metin.lines().find(|l| l.starts_with("SONUC")) {
        for p in satir.split_whitespace().skip(1) {
            if let Some((a, b)) = p.split_once('=') {
                alanlar.insert(a.into(), b.into());
            }
        }
    }
    let al = |a: &str| alanlar.get(a).cloned().unwrap_or_default();
    Kosu {
        durum: if alanlar.is_empty() {
            if cikti.status.code() == Some(3) { "SINIR".into() } else { "HATA".into() }
        } else {
            al("durum")
        },
        sure_ms: al("sure_ms").parse().unwrap_or(bas.elapsed().as_secs_f64() * 1000.0),
        adim: al("adim"),
        tepe_dugum: al("tepe_dugum"),
        tepe_klauz: al("tepe_klauz"),
    }
}

fn deney(args: &[String]) -> i32 {
    let sure = Duration::from_secs_f64(
        arg_al(args, "--sure").and_then(|s| s.parse().ok()).unwrap_or(20.0),
    );
    let cikti = PathBuf::from(arg_al(args, "--cikti").unwrap_or("sonuclar/sonuclar.csv".into()));
    let aileler: Vec<String> = arg_al(args, "--aile")
        .map(|s| s.split(',').map(String::from).collect())
        .unwrap_or(cnf::AILELER.iter().map(|s| s.to_string()).collect());
    let cdcl = arg_al(args, "--cdcl");
    let python = arg_al(args, "--python").unwrap_or("python3".into());
    let klasor = cikti.parent().unwrap_or(Path::new(".")).join("cnf");
    std::fs::create_dir_all(&klasor).unwrap();
    let ben = std::env::current_exe().unwrap();

    // (yöntem, eleme, literal sırası)
    let mut yapilandirmalar: Vec<(String, String, String)> = Vec::new();
    for sira in ["girdi", "rastgele", "bfs", "devrik"] {
        for e in ["sirali", "minderece"] {
            yapilandirmalar.push(("zdd".into(), e.into(), sira.into()));
        }
    }
    // İki sıranın ayrıştığı durumlar (Mengel 2023'ün BDD kurgusunun ZDD karşılığı)
    yapilandirmalar.push(("zdd".into(), "devrik".into(), "girdi".into()));
    yapilandirmalar.push(("zdd".into(), "girdi".into(), "devrik".into()));
    yapilandirmalar.push(("dp".into(), "minderece".into(), "-".into()));
    if cdcl.is_some() {
        yapilandirmalar.push(("cdcl".into(), "-".into(), "-".into()));
    }

    let mut csv = String::from(
        "aile,boyut,degisken,klauz,yontem,eleme,sira,durum,sure_ms,adim,tepe_dugum,tepe_klauz\n",
    );
    for aile in &aileler {
        let mut biten: Vec<bool> = vec![false; yapilandirmalar.len()];
        for n in boyutlar(aile) {
            let c = cnf::uret(aile, n, 1).unwrap();
            let dosya = klasor.join(format!("{aile}-{n}.cnf"));
            std::fs::write(&dosya, c.dimacs()).unwrap();
            for (i, (yontem, eleme, sira)) in yapilandirmalar.iter().enumerate() {
                if biten[i] {
                    continue;
                }
                // Devrik sırası olmayan ailede devrik, girdi sırasının kopyası olur
                if c.devrik.is_none() && (eleme == "devrik" || sira == "devrik") {
                    biten[i] = true;
                    continue;
                }
                let mut komut = if yontem == "cdcl" {
                    let mut k = Command::new(&python);
                    k.arg(cdcl.as_ref().unwrap()).arg(&dosya);
                    k
                } else {
                    let mut k = Command::new(&ben);
                    k.arg("coz").arg(&dosya).args(["--yontem", yontem, "--eleme", eleme]);
                    if sira != "-" {
                        k.args(["--sira", sira]);
                    }
                    k
                };
                let s = kos(&mut komut, sure);
                if s.durum != "SAT" && s.durum != "UNSAT" {
                    biten[i] = true;
                }
                eprintln!(
                    "{aile:>9} {n:>4}  {yontem:>4} {eleme:>9} {sira:>8}  {:>5} {:>10.1} ms",
                    s.durum, s.sure_ms
                );
                let _ = writeln!(
                    csv,
                    "{aile},{n},{},{},{yontem},{eleme},{sira},{},{:.1},{},{},{}",
                    c.degisken,
                    c.klauzlar.len(),
                    s.durum,
                    s.sure_ms,
                    s.adim,
                    s.tepe_dugum,
                    s.tepe_klauz
                );
                std::fs::write(&cikti, &csv).unwrap();
            }
            if biten.iter().all(|&b| b) {
                break;
            }
        }
    }
    eprintln!("yazıldı: {}", cikti.display());
    0
}

// ---------------------------------------------------------------- tablo

fn tablo(csv: &str) -> String {
    struct Satir {
        aile: String,
        boyut: usize,
        yapi: String,
        durum: String,
        sure: f64,
        dugum: String,
    }
    let mut satirlar = Vec::new();
    for l in csv.lines().skip(1) {
        let p: Vec<&str> = l.split(',').collect();
        if p.len() < 12 {
            continue;
        }
        let yapi = match p[4] {
            "zdd" => format!("ZDD {} / {}", p[5], p[6]),
            "dp" => "açık DP / minderece".to_string(),
            _ => "CDCL (CaDiCaL)".to_string(),
        };
        satirlar.push(Satir {
            aile: p[0].into(),
            boyut: p[1].parse().unwrap_or(0),
            yapi,
            durum: p[7].into(),
            sure: p[8].parse().unwrap_or(0.0),
            dugum: p[10].into(),
        });
    }
    let mut s = String::new();
    let mut aileler: Vec<String> = Vec::new();
    for r in &satirlar {
        if !aileler.contains(&r.aile) {
            aileler.push(r.aile.clone());
        }
    }
    for aile in &aileler {
        let _ = writeln!(s, "\n### {aile}\n");
        let _ = writeln!(s, "| Yöntem | Çözülen en büyük boyut | O boyutta süre | Tepe ZDD düğümü | İlk başarısızlık |");
        let _ = writeln!(s, "|---|---:|---:|---:|---|");
        let mut yapilar: Vec<String> = Vec::new();
        for r in satirlar.iter().filter(|r| &r.aile == aile) {
            if !yapilar.contains(&r.yapi) {
                yapilar.push(r.yapi.clone());
            }
        }
        for y in &yapilar {
            let ilgili: Vec<&Satir> =
                satirlar.iter().filter(|r| &r.aile == aile && &r.yapi == y).collect();
            let cozulen = ilgili.iter().filter(|r| r.durum == "SAT" || r.durum == "UNSAT").last();
            let basarisiz = ilgili.iter().find(|r| r.durum != "SAT" && r.durum != "UNSAT");
            let _ = writeln!(
                s,
                "| {y} | {} | {} | {} | {} |",
                cozulen.map(|r| r.boyut.to_string()).unwrap_or("-".into()),
                cozulen.map(|r| sure_yaz(r.sure)).unwrap_or("-".into()),
                cozulen.map(|r| if r.dugum.is_empty() { "-".into() } else { r.dugum.clone() }).unwrap_or("-".into()),
                basarisiz
                    .map(|r| format!("{} ({})", r.boyut, if r.durum == "ZAMAN" { "süre" } else if r.durum == "SINIR" { "bellek" } else { "hata" }))
                    .unwrap_or("yok".into()),
            );
        }
    }
    s
}

fn sure_yaz(ms: f64) -> String {
    if ms < 1000.0 { format!("{ms:.0} ms") } else { format!("{:.1} s", ms / 1000.0) }
}

#[cfg(test)]
mod testler {
    use super::*;
    use cnf::Rastgele;

    fn rastgele_cnf(r: &mut Rastgele) -> Cnf {
        let n = 3 + r.alt(10);
        let m = 1 + r.alt(5 * n);
        let klauzlar = (0..m)
            .map(|_| {
                let u = 1 + r.alt(4);
                (0..u)
                    .map(|_| {
                        let x = r.alt(n) as i32 + 1;
                        if r.sonraki() & 1 == 1 { -x } else { x }
                    })
                    .collect()
            })
            .collect();
        Cnf { degisken: n, klauzlar, devrik: None }
    }

    const ELEMELER: [Eleme; 5] =
        [Eleme::Sirali, Eleme::Ters, Eleme::MinDerece, Eleme::Girdi, Eleme::Devrik];
    const SIRALAR: [LitSira; 4] =
        [LitSira::Girdi, LitSira::Rastgele, LitSira::Bfs, LitSira::Devrik];

    #[test]
    fn rastgele_formullerde_kaba_kuvvetle_ayni() {
        let mut r = Rastgele::new(42);
        for _ in 0..600 {
            let c = rastgele_cnf(&mut r);
            let bek = acik::kaba_kuvvet(&c);
            assert_eq!(acik::dp_coz(&c, 1 << 20).sat, bek);
            for e in ELEMELER {
                for s in SIRALAR {
                    assert_eq!(coz::zdd_coz(&c, e, s, 1 << 22, false).sat, bek, "{e:?} {s:?}\n{}", c.dimacs());
                }
            }
        }
    }

    #[test]
    fn aileler_beklenen_sonucu_verir() {
        for (aile, n) in [("guvercin", 5), ("urquhart", 10), ("satranc", 4), ("izgara", 4)] {
            let c = cnf::uret(aile, n, 1).unwrap();
            // DIMACS'a yazıp geri okuyunca devrik sıra korunmalı
            let geri = Cnf::oku(&c.dimacs()).unwrap();
            assert_eq!(geri.klauzlar, c.klauzlar);
            assert_eq!(geri.devrik, c.devrik);
            if let Some(d) = &c.devrik {
                let mut s = d.clone();
                s.sort();
                assert_eq!(s, (1..=c.degisken).collect::<Vec<_>>(), "{aile} devrik bir permütasyon değil");
            }
            for e in ELEMELER {
                for s in SIRALAR {
                    assert!(!coz::zdd_coz(&c, e, s, 1 << 22, false).sat, "{aile} {e:?} {s:?}");
                }
            }
            assert!(!acik::dp_coz(&c, 1 << 20).sat, "{aile} dp");
        }
        // Tseitin'de yük çift olursa formül SAT olur: bunu kaba kuvvetle de doğrula
        let c = cnf::rastgele_3sat(14, 3);
        let bek = acik::kaba_kuvvet(&c);
        assert_eq!(coz::zdd_coz(&c, Eleme::MinDerece, LitSira::Bfs, 1 << 22, false).sat, bek);
    }
}
