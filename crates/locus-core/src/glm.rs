//! Differential expression with a negative-binomial generalised linear model,
//! following the published DESeq2 procedure (Love, Huber and Anders 2014):
//!
//! 1. size factors by the median of ratios;
//! 2. a design `~ batch + condition` fitted on ALL samples, so that every
//!    condition helps to estimate the variability;
//! 3. gene-wise dispersions by Cox–Reid adjusted profile likelihood, the
//!    parametric trend a0 + a1/mu, and maximum a posteriori shrinkage;
//! 4. Wald test of one contrast (optionally against a fold-change threshold),
//!    or a likelihood-ratio test of "any difference among the conditions";
//! 5. outlier genes flagged by Cook's distance;
//! 6. Benjamini–Hochberg with independent filtering;
//! 7. shrunken fold changes with a Cauchy prior (the apeglm model, Zhu et al. 2019).
//!
//! Known differences from DESeq2: outliers are flagged, never replaced (DESeq2
//! replaces them with 7 or more replicates), and the dispersion prior does not
//! use the simulation that DESeq2 applies with 3 or fewer residual degrees of
//! freedom. When the parametric trend cannot be fitted (very few genes) one
//! dispersion, the median, is used for all; DESeq2 fits a local regression.

use serde::Serialize;

pub struct Design<'a> {
    /// `counts[j][i]`: sample j, gene i
    pub counts: &'a [Vec<u32>],
    /// condition of each sample: 0 = reference, 1 = compared, 2.. = the others
    pub cond: &'a [usize],
    /// batch, donor or pair of each sample (all equal = no batch)
    pub batch: &'a [usize],
    pub fdr: f64,
    /// test |log2FC| > threshold instead of "different from zero"
    pub lfc_threshold: f64,
    /// likelihood-ratio test of all the conditions instead of B vs A
    pub lrt: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gene {
    pub base_mean: f64,
    pub mean_a: f64,
    pub mean_b: f64,
    pub log2fc: f64,
    pub lfc_se: Option<f64>,
    pub stat: Option<f64>,
    pub pvalue: Option<f64>,
    pub padj: Option<f64>,
    pub dispersion: Option<f64>,
    /// dispersion of the gene alone, before shrinkage, and the trend value
    pub disp_gene: Option<f64>,
    pub disp_trend: Option<f64>,
    pub shrunk_lfc: Option<f64>,
    /// a single sample drives the result (Cook's distance): p-value withheld
    pub outlier: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    pub size_factors: Vec<f64>,
    pub genes: Vec<Gene>,
    pub tested: bool,
    pub filter_threshold: f64,
    pub trend: (f64, f64),
    pub note: String,
    pub method: String,
    pub residual_df: usize,
    pub outliers: usize,
}

/// Median of ratios, exactly as DESeq2 (no rescaling of the factors).
pub fn size_factors(counts: &[Vec<u32>]) -> Vec<f64> {
    let m = counts.len();
    let n = counts.first().map_or(0, |c| c.len());
    let mut logs: Vec<Vec<f64>> = vec![Vec::new(); m];
    for i in 0..n {
        if counts.iter().any(|c| c[i] == 0) {
            continue;
        }
        let mean = counts.iter().map(|c| (c[i] as f64).ln()).sum::<f64>() / m as f64;
        for j in 0..m {
            logs[j].push((counts[j][i] as f64).ln() - mean);
        }
    }
    if logs.iter().all(|v| !v.is_empty()) {
        logs.into_iter().map(|mut v| median(&mut v).exp()).collect()
    } else {
        // no gene is expressed everywhere: library sizes relative to their geometric mean
        let tot: Vec<f64> = counts.iter().map(|c| c.iter().map(|&x| x as f64).sum::<f64>().max(1.0)).collect();
        let g = (tot.iter().map(|t| t.ln()).sum::<f64>() / m.max(1) as f64).exp();
        tot.into_iter().map(|t| t / g).collect()
    }
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let k = v.len() / 2;
    if v.len() % 2 == 1 { v[k] } else { (v[k - 1] + v[k]) / 2.0 }
}

// ---------- special functions ----------

pub fn lgamma(x: f64) -> f64 {
    // Stirling series after shifting x to ≥ 10
    let (mut x, mut s) = (x, 0.0);
    while x < 10.0 {
        s -= x.ln();
        x += 1.0;
    }
    let z = 1.0 / (x * x);
    s + (x - 0.5) * x.ln() - x + 0.918_938_533_204_672_8 + (1.0 / 12.0 - z * (1.0 / 360.0 - z * (1.0 / 1260.0 - z / 1680.0))) / x
}

fn trigamma(x: f64) -> f64 {
    let (mut x, mut s) = (x, 0.0);
    while x < 10.0 {
        s += 1.0 / (x * x);
        x += 1.0;
    }
    let z = 1.0 / (x * x);
    s + 1.0 / x + z / 2.0 + z / x * (1.0 / 6.0 - z * (1.0 / 30.0 - z / 42.0))
}

/// Upper regularised incomplete gamma Q(a, x).
pub fn gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let front = (a * x.ln() - x - lgamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut k) = (1.0 / a, 1.0 / a, a);
        for _ in 0..1000 {
            k += 1.0;
            term *= x / k;
            sum += term;
            if term < sum * 1e-16 {
                break;
            }
        }
        (1.0 - front * sum).max(0.0)
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1e300;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = 1.0 / nz(an * d + b);
            c = nz(b + an / c);
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        front * h
    }
}

fn nz(x: f64) -> f64 {
    if x.abs() < 1e-300 { 1e-300 } else { x }
}

/// Two-sided p-value of a standard normal statistic, accurate in the far tail.
fn normal_p(z: f64) -> f64 {
    gamma_q(0.5, z * z / 2.0)
}

fn beta_inc(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta_inc(b, a, 1.0 - x);
    }
    let front = (lgamma(a + b) - lgamma(a) - lgamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;
    let mut c = 1.0;
    let mut d = 1.0 / nz(1.0 - (a + b) * x / (a + 1.0));
    let mut h = d;
    for m in 1..500 {
        let m = m as f64;
        let aa = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / nz(1.0 + aa * d);
        c = nz(1.0 + aa / c);
        h *= d * c;
        let aa = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / nz(1.0 + aa * d);
        c = nz(1.0 + aa / c);
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-14 {
            break;
        }
    }
    front * h
}

/// Quantile of the F distribution.
fn f_quantile(p: f64, d1: f64, d2: f64) -> f64 {
    let cdf = |f: f64| beta_inc(d1 / 2.0, d2 / 2.0, d1 * f / (d1 * f + d2));
    let (mut lo, mut hi) = (0.0, 1.0);
    while cdf(hi) < p && hi < 1e12 {
        hi *= 2.0;
    }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if cdf(mid) < p { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.0
}

// ---------- small linear algebra ----------

type Mat = Vec<Vec<f64>>;

/// Inverse and log-determinant of a symmetric positive-definite matrix.
fn invert(a: &Mat) -> Option<(Mat, f64)> {
    let p = a.len();
    let mut l = vec![vec![0.0; p]; p];
    let mut logdet = 0.0;
    for i in 0..p {
        for j in 0..=i {
            let s: f64 = a[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                if !(s > 1e-300) {
                    return None;
                }
                l[i][i] = s.sqrt();
                logdet += s.ln();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    let mut inv = vec![vec![0.0; p]; p];
    for c in 0..p {
        let mut y = vec![0.0; p];
        for i in 0..p {
            let s: f64 = (0..i).map(|k| l[i][k] * y[k]).sum();
            y[i] = (if i == c { 1.0 } else { 0.0 } - s) / l[i][i];
        }
        for i in (0..p).rev() {
            let s: f64 = (i + 1..p).map(|k| l[k][i] * inv[k][c]).sum();
            inv[i][c] = (y[i] - s) / l[i][i];
        }
    }
    Some((inv, logdet))
}

fn xtwx(x: &Mat, w: &[f64], ridge: f64) -> Mat {
    let p = x[0].len();
    let mut a = vec![vec![0.0; p]; p];
    for (row, &wj) in x.iter().zip(w) {
        for r in 0..p {
            for c in 0..=r {
                a[r][c] += wj * row[r] * row[c];
            }
        }
    }
    for r in 0..p {
        a[r][r] += ridge;
        for c in r + 1..p {
            a[r][c] = a[c][r];
        }
    }
    a
}

// ---------- the model of one gene ----------

fn nb_loglik(y: &[f64], mu: &[f64], alpha: f64) -> f64 {
    let r = 1.0 / alpha;
    let lr = lgamma(r);
    y.iter()
        .zip(mu)
        .map(|(&y, &m)| lgamma(y + r) - lr - lgamma(y + 1.0) + if y > 0.0 { y * (m / (m + r)).ln() } else { 0.0 } - r * (1.0 + m * alpha).ln())
        .sum()
}

struct Beta {
    b: Vec<f64>,
    mu: Vec<f64>,
}

/// Iteratively re-weighted least squares on the natural-log scale.
/// `fixed`: contribution to the linear predictor that is not estimated.
fn irls(x: &Mat, y: &[f64], sf: &[f64], alpha: f64, fixed: Option<&[f64]>) -> Beta {
    let p = x[0].len();
    let off: Vec<f64> = (0..y.len()).map(|j| sf[j].ln() + fixed.map_or(0.0, |f| f[j])).collect();
    // start from the normalised counts, kept away from log 0
    let mut eta: Vec<f64> = (0..y.len()).map(|j| (y[j] / sf[j] + 0.1).ln() + sf[j].ln()).collect();
    let mut b = vec![0.0; p];
    let mut mu: Vec<f64> = eta.iter().map(|e| e.exp().max(0.5)).collect();
    for (e, m) in eta.iter_mut().zip(&mu) {
        *e = m.ln();
    }
    let mut last = f64::INFINITY;
    for it in 0..100 {
        let w: Vec<f64> = mu.iter().map(|&m| m / (1.0 + alpha * m)).collect();
        // the same very weak ridge as DESeq2 (1e-6 on the log2 scale): finite estimates for all-zero groups
        let Some((inv, _)) = invert(&xtwx(x, &w, 1e-6 / std::f64::consts::LN_2.powi(2))) else { break };
        let mut t = vec![0.0; p];
        for j in 0..y.len() {
            let z = eta[j] - off[j] + (y[j] - mu[j]) / mu[j];
            for r in 0..p {
                t[r] += x[j][r] * w[j] * z;
            }
        }
        for r in 0..p {
            b[r] = (0..p).map(|c| inv[r][c] * t[c]).sum::<f64>().clamp(-30.0, 30.0);
        }
        for j in 0..y.len() {
            eta[j] = (off[j] + (0..p).map(|r| x[j][r] * b[r]).sum::<f64>()).clamp(-30.0, 30.0);
            // expected counts are kept at 0.5 or more, as in DESeq2: finite changes when a condition has no reads
            mu[j] = eta[j].exp().max(0.5);
            eta[j] = mu[j].ln();
        }
        let dev = -2.0 * nb_loglik(y, &mu, alpha);
        if it > 0 && (dev - last).abs() / (dev.abs() + 0.1) < 1e-10 {
            break;
        }
        last = dev;
    }
    Beta { b, mu }
}

/// Maximum of a function of log(alpha): grid, then golden section around the best point.
fn maximise(lo: f64, hi: f64, steps: usize, f: impl Fn(f64) -> f64) -> f64 {
    let h = (hi - lo) / steps as f64;
    let mut best = (f64::NEG_INFINITY, lo);
    for k in 0..=steps {
        let x = lo + h * k as f64;
        let v = f(x);
        if v > best.0 {
            best = (v, x);
        }
    }
    let (mut a, mut b) = ((best.1 - h).max(lo), (best.1 + h).min(hi));
    let g = 0.618_033_988_749_895;
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    while b - a > 1e-6 {
        if fc > fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    (a + b) / 2.0
}

fn cox_reid(x: &Mat, y: &[f64], mu: &[f64], la: f64) -> f64 {
    let alpha = la.exp();
    let w: Vec<f64> = mu.iter().map(|&m| m / (1.0 + alpha * m)).collect();
    let ld = invert(&xtwx(x, &w, 0.0)).map_or(0.0, |v| v.1);
    nb_loglik(y, mu, alpha) - 0.5 * ld
}

// ---------- multiple testing ----------

pub fn bh(p: &[Option<f64>]) -> Vec<Option<f64>> {
    let mut idx: Vec<usize> = (0..p.len()).filter(|&i| p[i].is_some()).collect();
    let m = idx.len() as f64;
    idx.sort_by(|&a, &b| p[b].unwrap().total_cmp(&p[a].unwrap()));
    let mut out = vec![None; p.len()];
    let mut low = 1.0f64;
    for (k, &i) in idx.iter().enumerate() {
        low = low.min(p[i].unwrap() * m / (m - k as f64));
        out[i] = Some(low);
    }
    out
}

/// Cleveland's lowess (three robustness iterations), at the points themselves.
fn lowess(x: &[f64], y: &[f64], f: f64) -> Vec<f64> {
    let n = x.len();
    let k = ((f * n as f64 + 1e-7) as usize).clamp(2, n);
    let mut rw = vec![1.0; n];
    let mut fit = vec![0.0; n];
    for it in 0..4 {
        for i in 0..n {
            let mut d: Vec<f64> = x.iter().map(|v| (v - x[i]).abs()).collect();
            d.sort_by(f64::total_cmp);
            let h = d[k - 1];
            let (mut s, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for j in 0..n {
                let u = (x[j] - x[i]).abs();
                if u > 0.999 * h {
                    continue;
                }
                let w = rw[j] * if u > 0.001 * h { (1.0 - (u / h).powi(3)).powi(3) } else { 1.0 };
                s += w;
                sx += w * x[j];
                sy += w * y[j];
                sxx += w * x[j] * x[j];
                sxy += w * x[j] * y[j];
            }
            let det = s * sxx - sx * sx;
            fit[i] = if s <= 0.0 {
                y[i]
            } else if det.abs() < 1e-12 {
                sy / s
            } else {
                (sy * sxx - sx * sxy + x[i] * (s * sxy - sx * sy)) / det
            };
        }
        if it == 3 {
            break;
        }
        let res: Vec<f64> = (0..n).map(|i| (y[i] - fit[i]).abs()).collect();
        let cmad = 6.0 * median(&mut res.clone());
        if cmad < 1e-12 {
            break;
        }
        for i in 0..n {
            let r = res[i] / cmad;
            rw[i] = if r <= 0.001 { 1.0 } else if r > 0.999 { 0.0 } else { (1.0 - r * r).powi(2) };
        }
    }
    fit
}

/// Independent filtering on the mean of normalised counts, as in DESeq2.
fn filter_and_adjust(base: &[f64], p: &[Option<f64>], fdr: f64) -> (Vec<Option<f64>>, f64) {
    let n = base.len();
    let zero = base.iter().filter(|&&b| b == 0.0).count() as f64 / n.max(1) as f64;
    let top = if zero < 0.95 { 0.95 } else { 1.0 };
    let mut sorted = base.to_vec();
    sorted.sort_by(f64::total_cmp);
    let quantile = |q: f64| {
        let h = (n as f64 - 1.0) * q;
        let k = h.floor() as usize;
        sorted[k] + (h - k as f64) * (sorted[(k + 1).min(n - 1)] - sorted[k])
    };
    let theta: Vec<f64> = (0..50).map(|k| zero + (top - zero) * k as f64 / 49.0).collect();
    let mut rej = Vec::new();
    let mut all = Vec::new();
    for &t in &theta {
        let cut = quantile(t);
        let q = bh(&(0..n).map(|i| if base[i] >= cut { p[i] } else { None }).collect::<Vec<_>>());
        rej.push(q.iter().filter(|v| v.is_some_and(|v| v < fdr)).count() as f64);
        all.push((q, cut));
    }
    let best = rej.iter().cloned().fold(0.0, f64::max);
    let mut j = 0;
    if best > 10.0 {
        let fit = lowess(&theta, &rej, 0.2);
        let used: Vec<f64> = (0..50).filter(|&k| rej[k] > 0.0).map(|k| (rej[k] - fit[k]).powi(2)).collect();
        let sd = (used.iter().sum::<f64>() / used.len().max(1) as f64).sqrt();
        let thr = fit.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - sd;
        j = rej.iter().position(|&r| r > thr).unwrap_or(0);
    }
    all.swap_remove(j)
}

// ---------- the whole analysis ----------

fn dummies(v: &[usize]) -> Vec<usize> {
    let mut u = v.to_vec();
    u.sort_unstable();
    u.dedup();
    u.into_iter().skip(1).collect()
}

fn parallel<T: Send + Clone + Default>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(2, |x| x.get()).min(12);
    let chunk = n.div_ceil(threads).max(1);
    let mut out = vec![T::default(); n];
    std::thread::scope(|s| {
        for (k, part) in out.chunks_mut(chunk).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, o) in part.iter_mut().enumerate() {
                    *o = f(k * chunk + i);
                }
            });
        }
    });
    out
}

pub fn run(d: &Design) -> Result<Fit, String> {
    let m = d.counts.len();
    if m == 0 || d.cond.len() != m || d.batch.len() != m {
        return Err("one condition and one batch per sample are required".into());
    }
    let n = d.counts[0].len();
    let na = d.cond.iter().filter(|&&c| c == 0).count();
    let nb = d.cond.iter().filter(|&&c| c == 1).count();
    if na == 0 || nb == 0 {
        return Err("each of the two conditions needs at least one sample".into());
    }
    let sf = size_factors(d.counts);
    let (cl, bl) = (dummies(d.cond), dummies(d.batch));
    // columns: intercept, batches, conditions (the first condition column is B vs A)
    let full: Mat = (0..m)
        .map(|j| {
            let mut r = vec![1.0];
            r.extend(bl.iter().map(|&b| (d.batch[j] == b) as u8 as f64));
            r.extend(cl.iter().map(|&c| (d.cond[j] == c) as u8 as f64));
            r
        })
        .collect();
    let p = full[0].len();
    let kb = 1 + bl.len();
    if invert(&xtwx(&full, &vec![1.0; m], 0.0)).map_or(true, |v| v.1 < -20.0) {
        return Err("the batches and the conditions cannot be separated: every condition must share at least one batch with another one (for example, each donor measured in both conditions)".into());
    }
    let y: Vec<Vec<f64>> = (0..n).map(|i| (0..m).map(|j| d.counts[j][i] as f64).collect()).collect();
    let mean_in = |i: usize, c: Option<usize>| {
        let s: Vec<f64> = (0..m).filter(|&j| c.map_or(true, |c| d.cond[j] == c)).map(|j| y[i][j] / sf[j]).collect();
        s.iter().sum::<f64>() / s.len() as f64
    };
    let mut genes: Vec<Gene> = (0..n)
        .map(|i| {
            let (ma, mb) = (mean_in(i, Some(0)), mean_in(i, Some(1)));
            Gene { base_mean: mean_in(i, None), mean_a: ma, mean_b: mb, log2fc: if ma + mb > 0.0 { ((mb + 0.5) / (ma + 0.5)).log2() } else { 0.0 }, ..Default::default() }
        })
        .collect();
    if m <= p {
        return Ok(Fit {
            size_factors: sf,
            genes,
            tested: false,
            filter_threshold: 0.0,
            trend: (0.0, 0.0),
            note: "No replicates to measure the variability: only fold changes are shown. A statistical test needs biological replicates (at least three per condition are recommended).".into(),
            method: "GBX, fold changes only".into(),
            residual_df: 0,
            outliers: 0,
        });
    }
    let df = m - p;
    // identical design rows form a cell; when cells = columns the fitted means are the cell means
    let mut cells: Vec<Vec<usize>> = Vec::new();
    for j in 0..m {
        match cells.iter_mut().find(|c| full[c[0]] == full[j]) {
            Some(c) => c.push(j),
            None => cells.push(vec![j]),
        }
    }
    let linear = cells.len() == p;
    let live: Vec<bool> = genes.iter().map(|g| g.base_mean > 0.0).collect();
    let (la_min, la_max) = (1e-8f64.ln(), (10.0f64.max(m as f64)).ln());
    let mean_inv = sf.iter().map(|s| 1.0 / s).sum::<f64>() / m as f64;

    // projection of a least-squares fit on the design
    let gram = invert(&xtwx(&full, &vec![1.0; m], 0.0)).ok_or("singular design")?.0;
    let hat: Mat = (0..m)
        .map(|j| (0..m).map(|k| (0..p).map(|r| (0..p).map(|c| full[j][r] * gram[r][c] * full[k][c]).sum::<f64>()).sum()).collect())
        .collect();

    // gene-wise dispersions
    let fitted_mu = |i: usize| -> Vec<f64> {
        if linear {
            let mut mu = vec![0.0; m];
            for c in &cells {
                let q = c.iter().map(|&j| y[i][j] / sf[j]).sum::<f64>() / c.len() as f64;
                for &j in c {
                    mu[j] = (q * sf[j]).max(0.5);
                }
            }
            mu
        } else {
            let q: Vec<f64> = (0..m).map(|j| y[i][j] / sf[j]).collect();
            let mu = q.iter().sum::<f64>() / m as f64;
            let var = q.iter().map(|v| (v - mu).powi(2)).sum::<f64>() / (m as f64 - 1.0);
            let a = ((var - mean_inv * mu) / (mu * mu)).clamp(1e-8, 10.0);
            irls(&full, &y[i], &sf, a, None).mu.into_iter().map(|v| v.max(0.5)).collect()
        }
    };
    let gw: Vec<(f64, Vec<f64>)> = parallel(n, |i| {
        if !live[i] {
            return (f64::NAN, Vec::new());
        }
        let mu = fitted_mu(i);
        // As in DESeq2, a gene no more variable than counting noise (method of
        // moments and residuals of a linear fit) stays at the minimum and does
        // not enter the trend: a more conservative curve for weak genes.
        let q: Vec<f64> = (0..m).map(|j| y[i][j] / sf[j]).collect();
        let mean = genes[i].base_mean;
        let var = q.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (m as f64 - 1.0);
        let moments = (var - mean_inv * mean) / (mean * mean);
        let rough = (0..m)
            .map(|j| {
                let f = (0..m).map(|k| hat[j][k] * q[k]).sum::<f64>().max(1.0);
                ((q[j] - f).powi(2) - f) / (f * f)
            })
            .sum::<f64>()
            / df as f64;
        if moments.min(rough) <= 1e-8 {
            return (1e-8, mu);
        }
        let la = maximise(la_min, la_max, 40, |l| cox_reid(&full, &y[i], &mu, l));
        (la.exp(), mu)
    });

    // parametric trend (gamma GLM with identity link)
    let use_fit: Vec<usize> = (0..n).filter(|&i| live[i] && gw[i].0 > 1e-6).collect();
    let (mut a0, mut a1) = (0.1, 1.0);
    let mut ok = use_fit.len() >= 10;
    if ok {
        for _ in 0..20 {
            let (o0, o1) = (a0, a1);
            let keep: Vec<(f64, f64)> = use_fit
                .iter()
                .map(|&i| (1.0 / genes[i].base_mean, gw[i].0))
                .filter(|&(x, v)| (1e-4..15.0).contains(&(v / (a0 + a1 * x))))
                .collect();
            for _ in 0..50 {
                let (mut s00, mut s01, mut s11, mut t0, mut t1) = (0.0, 0.0, 0.0, 0.0, 0.0);
                for &(x, v) in &keep {
                    let w = 1.0 / (a0 + a1 * x).max(1e-10).powi(2);
                    s00 += w;
                    s01 += w * x;
                    s11 += w * x * x;
                    t0 += w * v;
                    t1 += w * x * v;
                }
                let det = s00 * s11 - s01 * s01;
                let (n0, n1) = ((t0 * s11 - t1 * s01) / det, (s00 * t1 - s01 * t0) / det);
                let done = (n0 - a0).abs() < 1e-10 * n0.abs() && (n1 - a1).abs() < 1e-10 * n1.abs();
                a0 = n0;
                a1 = n1;
                if done {
                    break;
                }
            }
            if !(a0 > 0.0 && a1 > 0.0) {
                ok = false;
                break;
            }
            if (a0 / o0).ln().powi(2) + (a1 / o1).ln().powi(2) < 1e-6 {
                break;
            }
        }
    }
    if !ok {
        // no parametric trend: one value for all the genes (their median)
        a0 = median(&mut use_fit.iter().map(|&i| gw[i].0).collect::<Vec<_>>()).max(1e-8);
        if use_fit.is_empty() {
            a0 = 0.1;
        }
        a1 = 0.0;
    }
    let trend = |i: usize| a0 + a1 / genes[i].base_mean;

    // prior width, then shrinkage
    let mut resid: Vec<f64> = use_fit.iter().map(|&i| gw[i].0.ln() - trend(i).ln()).collect();
    let med = median(&mut resid);
    let mut dev: Vec<f64> = resid.iter().map(|r| (r - med).abs()).collect();
    let var_log = (1.4826 * median(&mut dev)).powi(2);
    let prior = (var_log - trigamma(df as f64 / 2.0)).max(0.25);
    let reduced: Mat = full.iter().map(|r| r[..kb].to_vec()).collect();
    let cook_cut = f_quantile(0.99, p as f64, df as f64);
    let cook_samples: Vec<usize> = cells.iter().filter(|c| c.len() >= 3).flatten().copied().collect();
    let two_groups = cl.len() == 1 && bl.is_empty();
    let ln2 = std::f64::consts::LN_2;

    let fits: Vec<Gene> = parallel(n, |i| {
        let mut g = genes[i].clone();
        if !live[i] {
            return g;
        }
        let (dg, mu0) = &gw[i];
        let lt = trend(i).ln();
        let alpha = if dg.ln() > lt + 2.0 * var_log.sqrt() {
            *dg // far above the trend: the gene keeps its own value
        } else {
            maximise(la_min, la_max, 40, |l| cox_reid(&full, &y[i], mu0, l) - (l - lt).powi(2) / (2.0 * prior)).exp()
        };
        g.dispersion = Some(alpha);
        g.disp_gene = Some(*dg);
        g.disp_trend = Some(lt.exp());
        let f = irls(&full, &y[i], &sf, alpha, None);
        let w: Vec<f64> = f.mu.iter().map(|&u| u / (1.0 + alpha * u)).collect();
        let Some((inv, _)) = invert(&xtwx(&full, &w, 1e-6 / ln2.powi(2))) else { return g };
        g.log2fc = f.b[kb] / ln2;
        let se = inv[kb][kb].sqrt() / ln2;
        g.lfc_se = Some(se);
        if d.lrt {
            let r = irls(&reduced, &y[i], &sf, alpha, None);
            let stat = (2.0 * (nb_loglik(&y[i], &f.mu, alpha) - nb_loglik(&y[i], &r.mu, alpha))).max(0.0);
            g.stat = Some(stat);
            g.pvalue = Some(gamma_q(cl.len() as f64 / 2.0, stat / 2.0));
        } else if d.lfc_threshold > 0.0 {
            let z = ((g.log2fc.abs() - d.lfc_threshold) / se).max(0.0);
            g.stat = Some(z * g.log2fc.signum());
            g.pvalue = Some(normal_p(z)); // 2·P(Z > z), 1 when below the threshold
        } else {
            let z = g.log2fc / se;
            g.stat = Some(z);
            g.pvalue = Some(normal_p(z));
        }
        // Cook's distance with a robust dispersion
        if !cook_samples.is_empty() {
            let v = cells.iter().filter(|c| c.len() >= 3).map(|c| trimmed_variance(&c.iter().map(|&j| y[i][j] / sf[j]).collect::<Vec<_>>())).fold(0.0, f64::max);
            let ar = ((v - g.base_mean) / g.base_mean.powi(2)).max(0.04);
            let mut worst = (0.0, 0);
            for &j in &cook_samples {
                let h: f64 = w[j] * (0..p).map(|r| full[j][r] * (0..p).map(|c| inv[r][c] * full[j][c]).sum::<f64>()).sum::<f64>();
                let mu = f.mu[j];
                let c = (y[i][j] - mu).powi(2) / (mu + ar * mu * mu) / p as f64 * h / (1.0 - h).powi(2);
                if c > worst.0 {
                    worst = (c, j);
                }
            }
            // with two groups, three higher counts elsewhere mean the sample is not an isolated peak
            let isolated = !two_groups || y[i].iter().filter(|&&v| v > y[i][worst.1]).count() < 3;
            if worst.0 > cook_cut && isolated {
                g.outlier = true;
                g.pvalue = None;
            }
        }
        g
    });
    genes = fits;

    // shrunken fold changes: Cauchy prior whose scale comes from all the genes
    let est: Vec<(f64, f64)> = genes.iter().filter_map(|g| g.lfc_se.map(|s| (g.log2fc * ln2, (s * ln2).powi(2)))).filter(|&(b, _)| b.abs() < 10.0).collect();
    let score = |a: f64| {
        let (mut num, mut den) = (0.0, 0.0);
        for &(b, s) in &est {
            let w = 0.5 / (a + s).powi(2);
            num += (b * b - s) * w;
            den += w;
        }
        num / den - a
    };
    let (mut lo, mut hi) = (1e-6f64, 400.0f64);
    if est.is_empty() || score(lo) < 0.0 {
        hi = lo;
    }
    for _ in 0..80 {
        let mid = (lo * hi).sqrt();
        if score(mid) > 0.0 { lo = mid } else { hi = mid }
    }
    let scale = lo.sqrt().min(1.0).max(1e-3);
    let others: Mat = full.iter().map(|r| r.iter().enumerate().filter(|(c, _)| *c != kb).map(|(_, v)| *v).collect()).collect();
    let shr: Vec<Option<f64>> = parallel(n, |i| {
        let g = &genes[i];
        let (Some(alpha), Some(_)) = (g.dispersion, g.lfc_se) else { return None };
        let mle = g.log2fc * ln2;
        if mle.abs() < 1e-9 {
            return Some(0.0);
        }
        // the posterior mode lies between zero and the estimate
        let t = maximise(0.0, 1.0, 24, |t| {
            let b = t * mle;
            let fixed: Vec<f64> = (0..m).map(|j| full[j][kb] * b).collect();
            nb_loglik(&y[i], &irls(&others, &y[i], &sf, alpha, Some(&fixed)).mu, alpha) - (1.0 + (b / scale).powi(2)).ln()
        });
        Some(t * mle / ln2)
    });
    for (g, s) in genes.iter_mut().zip(shr) {
        g.shrunk_lfc = s;
    }

    let base: Vec<f64> = genes.iter().map(|g| g.base_mean).collect();
    let pv: Vec<Option<f64>> = genes.iter().map(|g| g.pvalue).collect();
    let (q, cut) = filter_and_adjust(&base, &pv, d.fdr);
    for (g, q) in genes.iter_mut().zip(q) {
        g.padj = q;
    }
    let outliers = genes.iter().filter(|g| g.outlier).count();
    let test = if d.lrt {
        "likelihood-ratio test across all the conditions".to_string()
    } else if d.lfc_threshold > 0.0 {
        format!("Wald test of |log2 fold change| > {}", d.lfc_threshold)
    } else {
        "Wald test".to_string()
    };
    Ok(Fit {
        size_factors: sf,
        genes,
        tested: true,
        filter_threshold: cut,
        trend: (a0, a1),
        note: String::new(),
        method: format!("GBX negative-binomial GLM (DESeq2 procedure), {}{}", test, if bl.is_empty() { "" } else { ", adjusted for batch" }),
        residual_df: df,
        outliers,
    })
}

/// Trimmed variance of a cell, scaled to be unbiased for normal data (as in DESeq2).
fn trimmed_variance(v: &[f64]) -> f64 {
    let n = v.len();
    let (trim, scale) = if n <= 3 { (1.0 / 3.0, 2.04) } else if n <= 23 { (0.25, 1.86) } else { (0.125, 1.51) };
    let tmean = |v: &[f64], f: f64| {
        let mut s = v.to_vec();
        s.sort_by(f64::total_cmp);
        let k = (n as f64 * f + 1e-9).floor() as usize;
        let c = &s[k..n - k];
        c.iter().sum::<f64>() / c.len() as f64
    };
    let mu = tmean(v, trim);
    let sq: Vec<f64> = v.iter().map(|x| (x - mu).powi(2)).collect();
    scale * tmean(&sq, trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_functions() {
        assert!((lgamma(5.0) - 24f64.ln()).abs() < 1e-10);
        assert!((lgamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-9);
        assert!((normal_p(1.959963985) - 0.05).abs() < 1e-8);
        assert!((gamma_q(1.0, 2.995732274) - 0.05).abs() < 1e-8); // chi2 with 2 df
        assert!((f_quantile(0.99, 2.0, 4.0) - 18.0).abs() < 1e-3);
    }

    #[test]
    fn confounded_batches_are_refused() {
        let c = vec![vec![10, 20, 30]; 4];
        let e = run(&Design { counts: &c, cond: &[0, 0, 1, 1], batch: &[0, 0, 1, 1], fdr: 0.05, lfc_threshold: 0.0, lrt: false });
        assert!(e.unwrap_err().contains("cannot be separated"));
    }

    #[test]
    fn no_replicates_no_test() {
        let c = vec![vec![10, 20, 30], vec![20, 20, 60]];
        let r = run(&Design { counts: &c, cond: &[0, 1], batch: &[0, 0], fdr: 0.05, lfc_threshold: 0.0, lrt: false }).unwrap();
        assert!(!r.tested && r.genes[0].pvalue.is_none());
    }
}
