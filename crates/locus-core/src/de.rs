//! Differential expression between two conditions, following the DESeq2
//! approach in a simplified, self-contained form:
//!
//! 1. size factors by the median-of-ratios method;
//! 2. gene-wise negative-binomial dispersions (method of moments within
//!    conditions);
//! 3. a dispersion trend alpha(mu) = a0 + a1 / mu fitted by iteratively
//!    re-weighted least squares, and empirical-Bayes shrinkage of the
//!    gene-wise values towards it (in log space, as DESeq2 does);
//! 4. a Wald test on the log2 fold change of the condition means;
//! 5. Benjamini–Hochberg adjusted p-values with independent filtering on the
//!    mean of normalised counts.
//!
//! Differences from DESeq2: no Cook's-distance outlier handling, no LFC
//! shrinkage (apeglm), means from normalised counts instead of a full GLM fit.
//! Results are close to DESeq2 for simple two-group designs and are meant for
//! exploration; publication analyses should be confirmed with DESeq2.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneResult {
    pub base_mean: f64,
    pub mean_a: f64,
    pub mean_b: f64,
    pub log2fc: f64,
    pub lfc_se: Option<f64>,
    pub stat: Option<f64>,
    pub pvalue: Option<f64>,
    pub padj: Option<f64>,
    pub dispersion: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeResult {
    pub size_factors: Vec<f64>,
    pub genes: Vec<GeneResult>,
    /// statistics are only computed when at least one condition has replicates
    pub tested: bool,
    pub filter_threshold: f64,
    pub trend: (f64, f64),
    pub note: String,
}

/// Median-of-ratios size factors (genes with a zero in any sample are skipped).
pub fn size_factors(counts: &[Vec<u32>]) -> Vec<f64> {
    let m = counts.len();
    if m == 0 {
        return Vec::new();
    }
    let n = counts[0].len();
    let mut logs: Vec<Vec<f64>> = vec![Vec::new(); m];
    for i in 0..n {
        if counts.iter().any(|c| c[i] == 0) {
            continue;
        }
        let lg: Vec<f64> = counts.iter().map(|c| (c[i] as f64).ln()).collect();
        let mean = lg.iter().sum::<f64>() / m as f64;
        for j in 0..m {
            logs[j].push(lg[j] - mean);
        }
    }
    let raw: Vec<f64> = logs
        .into_iter()
        .zip(counts)
        .map(|(mut v, col)| {
            if v.is_empty() {
                // fall back to library size relative to the mean
                let tot: f64 = col.iter().map(|&x| x as f64).sum();
                return tot.max(1.0);
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med = if v.len() % 2 == 1 { v[v.len() / 2] } else { (v[v.len() / 2 - 1] + v[v.len() / 2]) / 2.0 };
            med.exp()
        })
        .collect::<Vec<f64>>();
    // scale so the geometric mean of the factors is 1, as DESeq2 does
    let g = (raw.iter().map(|x| x.ln()).sum::<f64>() / raw.len().max(1) as f64).exp();
    raw.into_iter().map(|x| x / g).collect()
}

fn trigamma(x: f64) -> f64 {
    // asymptotic series after shifting x up
    let mut x = x;
    let mut acc = 0.0;
    while x < 6.0 {
        acc += 1.0 / (x * x);
        x += 1.0;
    }
    let x2 = 1.0 / (x * x);
    acc + 1.0 / x + x2 / 2.0 + (1.0 / 6.0 - x2 * (1.0 / 30.0 - x2 * (1.0 / 42.0 - x2 / 30.0))) * x2 / x
}

fn digamma(x: f64) -> f64 {
    let mut x = x;
    let mut acc = 0.0;
    while x < 6.0 {
        acc -= 1.0 / x;
        x += 1.0;
    }
    let x2 = 1.0 / (x * x);
    acc + x.ln() - 0.5 / x - x2 * (1.0 / 12.0 - x2 * (1.0 / 120.0 - x2 / 252.0))
}

/// Standard normal upper tail.
fn norm_sf(z: f64) -> f64 {
    0.5 * erfc(z / std::f64::consts::SQRT_2)
}

fn erfc(x: f64) -> f64 {
    // Numerical Recipes erfcc, fractional error < 1.2e-7
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t * (-z * z - 1.26551223
        + t * (1.00002368
            + t * (0.37409196
                + t * (0.09678418
                    + t * (-0.18628806 + t * (0.27886807 + t * (-1.13520398 + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277)))))))))
        .exp();
    if x >= 0.0 {
        r
    } else {
        2.0 - r
    }
}

fn bh(p: &[Option<f64>]) -> Vec<Option<f64>> {
    let mut idx: Vec<usize> = (0..p.len()).filter(|&i| p[i].is_some()).collect();
    let m = idx.len() as f64;
    idx.sort_by(|&a, &b| p[b].unwrap().partial_cmp(&p[a].unwrap()).unwrap());
    let mut out = vec![None; p.len()];
    let mut min_so_far = 1.0f64;
    for (rank_from_top, &i) in idx.iter().enumerate() {
        let rank = m - rank_from_top as f64; // 1-based rank in ascending order
        let v = (p[i].unwrap() * m / rank).min(1.0);
        min_so_far = min_so_far.min(v);
        out[i] = Some(min_so_far);
    }
    out
}

/// `counts[j][i]`: sample j, gene i. `groups[j]`: 0 = reference (A), 1 = B,
/// other values are ignored.
pub fn run(counts: &[Vec<u32>], groups: &[u8], alpha_fdr: f64) -> Result<DeResult, String> {
    let sel: Vec<usize> = (0..counts.len()).filter(|&j| groups[j] <= 1).collect();
    let a: Vec<usize> = sel.iter().copied().filter(|&j| groups[j] == 0).collect();
    let b: Vec<usize> = sel.iter().copied().filter(|&j| groups[j] == 1).collect();
    if a.is_empty() || b.is_empty() {
        return Err("each of the two conditions needs at least one sample".into());
    }
    let cols: Vec<Vec<u32>> = sel.iter().map(|&j| counts[j].clone()).collect();
    let sf_sel = size_factors(&cols);
    let mut sf = vec![1.0; counts.len()];
    for (k, &j) in sel.iter().enumerate() {
        sf[j] = sf_sel[k];
    }
    let n = counts[0].len();
    let norm = |j: usize, i: usize| counts[j][i] as f64 / sf[j];
    let mean_of = |g: &[usize], i: usize| g.iter().map(|&j| norm(j, i)).sum::<f64>() / g.len() as f64;
    let tested = a.len() >= 2 || b.len() >= 2;

    let mut genes: Vec<GeneResult> = (0..n)
        .map(|i| {
            let ma = mean_of(&a, i);
            let mb = mean_of(&b, i);
            let base = sel.iter().map(|&j| norm(j, i)).sum::<f64>() / sel.len() as f64;
            // log2 fold change of normalised means; a small offset avoids
            // infinities when a condition has no reads (reported as such)
            let eps = 0.5 / sel.iter().map(|&j| sf[j]).sum::<f64>() * sel.len() as f64;
            let lfc = ((mb.max(eps)) / (ma.max(eps))).log2();
            GeneResult {
                base_mean: base,
                mean_a: ma,
                mean_b: mb,
                log2fc: if ma == 0.0 && mb == 0.0 { 0.0 } else { lfc },
                lfc_se: None,
                stat: None,
                pvalue: None,
                padj: None,
                dispersion: None,
            }
        })
        .collect();

    if !tested {
        return Ok(DeResult {
            size_factors: sf,
            genes,
            tested: false,
            filter_threshold: 0.0,
            trend: (0.0, 0.0),
            note: "No replicates: only fold changes are shown. A statistical test needs at least two samples in one condition (three per condition is recommended).".into(),
        });
    }

    // --- gene-wise dispersion, method of moments pooled within conditions ---
    let mut disp_gene = vec![f64::NAN; n];
    let dof = (a.len() - 1) + (b.len() - 1);
    let mean_inv_sf = sel.iter().map(|&j| 1.0 / sf[j]).sum::<f64>() / sel.len() as f64;
    for (i, d) in disp_gene.iter_mut().enumerate() {
        let mu = genes[i].base_mean;
        if mu <= 0.0 {
            continue;
        }
        let mut ss = 0.0;
        for g in [&a, &b] {
            if g.len() < 2 {
                continue;
            }
            let m = mean_of(g, i);
            ss += g.iter().map(|&j| (norm(j, i) - m).powi(2)).sum::<f64>();
        }
        let var = ss / dof as f64;
        *d = ((var - mu * mean_inv_sf) / (mu * mu)).max(1e-8);
    }

    // --- trend alpha = a0 + a1/mu by iteratively re-weighted least squares ---
    let usable: Vec<usize> = (0..n).filter(|&i| genes[i].base_mean > 1.0 && disp_gene[i] > 1e-7).collect();
    let (mut a0, mut a1) = (0.1, 1.0);
    if usable.len() >= 10 {
        let mut keep = usable.clone();
        for _ in 0..30 {
            // weighted LS of d on [1, 1/mu] with weights 1/fit^2 (gamma family)
            let (mut s00, mut s01, mut s11, mut t0, mut t1) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for &i in &keep {
                let x = 1.0 / genes[i].base_mean;
                let fit = (a0 + a1 * x).max(1e-8);
                let w = 1.0 / (fit * fit);
                s00 += w;
                s01 += w * x;
                s11 += w * x * x;
                t0 += w * disp_gene[i];
                t1 += w * x * disp_gene[i];
            }
            let det = s00 * s11 - s01 * s01;
            if det.abs() < 1e-300 {
                break;
            }
            let na0 = (t0 * s11 - t1 * s01) / det;
            let na1 = (s00 * t1 - s01 * t0) / det;
            let (na0, na1) = (na0.max(1e-8), na1.max(0.0));
            let converged = ((na0 - a0).abs() / a0.max(1e-8) < 1e-6) && ((na1 - a1).abs() / a1.max(1e-8) < 1e-6);
            a0 = na0;
            a1 = na1;
            // drop dispersion outliers as DESeq2 does
            keep = usable
                .iter()
                .copied()
                .filter(|&i| {
                    let r = disp_gene[i] / (a0 + a1 / genes[i].base_mean);
                    (1e-4..15.0).contains(&r)
                })
                .collect();
            if converged {
                break;
            }
        }
    } else {
        // too few genes for a trend: use the median gene-wise dispersion
        let mut v: Vec<f64> = usable.iter().map(|&i| disp_gene[i]).collect();
        v.sort_by(|x, y| x.partial_cmp(y).unwrap());
        a0 = v.get(v.len() / 2).copied().unwrap_or(0.1);
        a1 = 0.0;
    }
    let trend = |mu: f64| (a0 + a1 / mu.max(1e-8)).max(1e-8);

    // --- empirical-Bayes shrinkage in log space ---
    let samp_var = trigamma(dof as f64 / 2.0);
    let half0 = dof as f64 / 2.0;
    let bias0 = digamma(half0) - half0.ln();
    let resid: Vec<f64> = usable
        .iter()
        .map(|&i| {
            let t = trend(genes[i].base_mean);
            disp_gene[i].max(t / 20.0).ln() - bias0 - t.ln()
        })
        .collect();
    let prior_var = if resid.len() > 1 {
        // robust variance from the median absolute deviation
        let mut r = resid.clone();
        r.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let med = r[r.len() / 2];
        let mut dev: Vec<f64> = r.iter().map(|x| (x - med).abs()).collect();
        dev.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let mad = 1.4826 * dev[dev.len() / 2];
        (mad * mad - samp_var).max(0.25)
    } else {
        0.25
    };

    let half = dof as f64 / 2.0;
    let log_bias = digamma(half) - half.ln();
    let mut pvals = vec![None; n];
    for i in 0..n {
        let g = &mut genes[i];
        if g.base_mean <= 0.0 {
            continue;
        }
        let t = trend(g.base_mean).ln();
        let alpha = if disp_gene[i].is_finite() {
            // log of a moment estimate with few degrees of freedom is biased
            // low by E[log(chi2_d / d)] = digamma(d/2) - ln(d/2); estimates at
            // or near zero carry little information, so they are floored at a
            // fraction of the trend instead of pulling the prior towards 1e-8
            let floor = trend(g.base_mean) / 20.0;
            let lg = disp_gene[i].max(floor).ln() - log_bias;
            let map = (lg / samp_var + t / prior_var) / (1.0 / samp_var + 1.0 / prior_var);
            // gene-wise value kept when far above the trend (DESeq2 rule)
            if lg > t + 2.0 * prior_var.sqrt() {
                lg.exp()
            } else {
                map.exp()
            }
        } else {
            t.exp()
        };
        g.dispersion = Some(alpha);
        // Wald test: var(log mu_g) = 1 / sum_j (s_j mu / (1 + alpha s_j mu))
        let info = |grp: &[usize], mu: f64| -> f64 {
            grp.iter()
                .map(|&j| {
                    let m = sf[j] * mu;
                    m / (1.0 + alpha * m)
                })
                .sum::<f64>()
        };
        let eps = 0.5 / sel.iter().map(|&j| sf[j]).sum::<f64>() * sel.len() as f64;
        let (ma, mb) = (g.mean_a.max(eps), g.mean_b.max(eps));
        let var_ln = 1.0 / info(&a, ma) + 1.0 / info(&b, mb);
        let se = var_ln.sqrt() / std::f64::consts::LN_2;
        let stat = g.log2fc / se;
        let p = (2.0 * norm_sf(stat.abs())).min(1.0);
        g.lfc_se = Some(se);
        g.stat = Some(stat);
        g.pvalue = Some(p);
        pvals[i] = Some(p);
    }

    // --- independent filtering on the mean of normalised counts ---
    let mut means: Vec<f64> = genes.iter().map(|g| g.base_mean).collect();
    means.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let mut best = (0usize, 0.0f64, bh(&pvals));
    let mut best_rej = best.2.iter().filter(|q| q.map(|v| v < alpha_fdr).unwrap_or(false)).count();
    for step in 1..20 {
        let theta = step as f64 * 0.05;
        let cut = means[((means.len() as f64 - 1.0) * theta) as usize];
        let filtered: Vec<Option<f64>> = (0..n).map(|i| if genes[i].base_mean > cut { pvals[i] } else { None }).collect();
        let q = bh(&filtered);
        let rej = q.iter().filter(|q| q.map(|v| v < alpha_fdr).unwrap_or(false)).count();
        // only filter when it clearly helps (DESeq2 smooths this curve; with few
        // rejections a single extra hit is noise)
        if rej >= best_rej + 2 && rej as f64 >= best_rej as f64 * 1.1 {
            best_rej = rej;
            best = (step, cut, q);
        }
    }
    let (_, cut, padj) = best;
    for (g, q) in genes.iter_mut().zip(padj) {
        g.padj = q;
    }
    Ok(DeResult {
        size_factors: sf,
        genes,
        tested: true,
        filter_threshold: cut,
        trend: (a0, a1),
        note: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_factors_recover_scaling() {
        let base: Vec<u32> = (1..200).map(|i| (i * 7 % 97 + 5) as u32).collect();
        let doubled: Vec<u32> = base.iter().map(|&x| x * 2).collect();
        let sf = size_factors(&[base.clone(), doubled]);
        assert!((sf[1] / sf[0] - 2.0).abs() < 1e-9);
    }

    #[test]
    fn detects_a_real_change() {
        // 3 vs 3 with noise; gene 0 is 8x up
        let mut x: u64 = 7;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % 1000) as f64 / 1000.0
        };
        let mut counts = vec![vec![0u32; 300]; 6];
        for i in 0..300 {
            let mu = 50.0 + (i % 40) as f64 * 10.0;
            for j in 0..6 {
                let f = if i == 0 && j >= 3 { 8.0 } else { 1.0 };
                counts[j][i] = (mu * f * (0.85 + 0.3 * rnd())).round() as u32;
            }
        }
        let r = run(&counts, &[0, 0, 0, 1, 1, 1], 0.05).unwrap();
        assert!(r.tested);
        let g0 = &r.genes[0];
        assert!((g0.log2fc - 3.0).abs() < 0.3, "{}", g0.log2fc);
        assert!(g0.padj.unwrap() < 1e-6);
        let false_pos = r.genes[1..].iter().filter(|g| g.padj.map(|p| p < 0.05).unwrap_or(false)).count();
        assert!(false_pos <= 3, "{} false positives", false_pos);
    }

    #[test]
    fn no_replicates_gives_fold_changes_only() {
        let r = run(&[vec![10, 20, 30], vec![20, 20, 60]], &[0, 1], 0.05).unwrap();
        assert!(!r.tested);
        assert!(r.genes[0].pvalue.is_none());
    }

    #[test]
    fn bh_matches_known_values() {
        let q = bh(&[Some(0.01), Some(0.04), Some(0.03), Some(0.2)]);
        let q: Vec<f64> = q.into_iter().map(|v| v.unwrap()).collect();
        assert!((q[0] - 0.04).abs() < 1e-12);
        assert!((q[1] - 0.0533333333).abs() < 1e-8);
        assert!((q[2] - 0.0533333333).abs() < 1e-8);
        assert!((q[3] - 0.2).abs() < 1e-12);
    }
}

