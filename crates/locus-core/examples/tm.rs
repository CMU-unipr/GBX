fn main() {
    let s = locus_core::primer::PrimerSettings::default();
    for p in std::env::args().skip(1) {
        println!("{}\t{:.2}", p, locus_core::primer::tm(p.as_bytes(), &s));
    }
}
