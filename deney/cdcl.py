"""Karşılaştırma için CDCL çözücüsü: PySAT üzerinden CaDiCaL 1.9.5.

Kullanım: python cdcl.py dosya.cnf
Çıktı biçimi zddsat coz ile aynıdır (SONUC satırı), deney düzeneği bunu okur.
"""
import sys
import time

from pysat.formula import CNF
from pysat.solvers import Cadical195

f = CNF(from_file=sys.argv[1])
with Cadical195(bootstrap_with=f.clauses) as s:
    t = time.perf_counter()
    sat = s.solve()
    ms = (time.perf_counter() - t) * 1000
    durum = "SAT" if sat else "UNSAT"
    print("s", "SATISFIABLE" if sat else "UNSATISFIABLE")
    print(f"SONUC durum={durum} sure_ms={ms:.1f} adim= tepe_dugum= tepe_klauz=")
