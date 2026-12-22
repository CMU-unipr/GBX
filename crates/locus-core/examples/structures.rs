//! Hairpin and dimer energies of oligo pairs read from standard input (two per line).
use locus_core::{primer::PrimerSettings, thermo};
fn main() {
    let s = PrimerSettings::default();
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let v: Vec<&str> = l.split_whitespace().collect();
        let (a, b) = (v[0].as_bytes(), v[1].as_bytes());
        let f = |t: thermo::Structure| format!("{}\t{}", t.dg, t.tm.map_or("NA".into(), |x| x.to_string()));
        println!("{}\t{}\t{}\t{}", l.replace(' ', "\t"), f(thermo::hairpin(a, &s)), f(thermo::dimer(a, a, &s)), f(thermo::dimer(a, b, &s)));
    }
}
