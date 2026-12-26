//! Linear algebra on small to middling matrices, as rows of numbers.
pub type Mat = Vec<Vec<f64>>;

pub fn size(a: &Mat) -> (usize, usize) { (a.len(), a.first().map_or(0, Vec::len)) }
/// All rows as long as the first.
pub fn even(a: &Mat) -> Result<(), String> {
    if a.iter().any(|r| r.len() != a[0].len()) { Err("The rows of the matrix are not of the same length.".into()) } else { Ok(()) }
}
pub fn square(a: &Mat) -> Result<usize, String> {
    even(a)?;
    let (m, n) = size(a);
    if m == n { Ok(n) } else { Err(format!("The matrix must be square, but it has {m} rows and {n} columns.")) }
}
pub fn unit(n: usize) -> Mat { (0..n).map(|k| (0..n).map(|j| if j == k { 1.0 } else { 0.0 }).collect()).collect() }
pub fn flip(a: &Mat) -> Mat { (0..size(a).1).map(|j| a.iter().map(|r| r[j]).collect()).collect() }
pub fn dot(a: &[f64], b: &[f64]) -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
pub fn times(a: &Mat, b: &Mat) -> Result<Mat, String> {
    even(a)?;
    even(b)?;
    if size(a).1 != size(b).0 {
        return Err(format!("The first matrix has {} columns, but the second has {} rows. They must be the same number.", size(a).1, size(b).0));
    }
    let b = flip(b);
    Ok(a.iter().map(|r| b.iter().map(|c| dot(r, c)).collect()).collect())
}
/// LU with the largest pivots: the factors in one matrix, the order of the
/// rows and the sign of that order. Singular ones have a 0 on the diagonal.
pub fn lu(a: &Mat) -> Result<(Mat, Vec<usize>, f64), String> {
    let n = square(a)?;
    let (mut a, mut order, mut sign) = (a.clone(), (0..n).collect::<Vec<_>>(), 1.0);
    for k in 0..n {
        let p = (k..n).fold(k, |b, i| if a[i][k].abs() > a[b][k].abs() { i } else { b });
        if p != k {
            a.swap(p, k);
            order.swap(p, k);
            sign = -sign;
        }
        if a[k][k] == 0.0 { continue; }
        let (top, rest) = a.split_at_mut(k + 1);
        for r in rest {
            r[k] /= top[k][k];
            let f = r[k];
            for j in k + 1..n { r[j] -= f * top[k][j]; }
        }
    }
    Ok((a, order, sign))
}
pub fn det(a: &Mat) -> Result<f64, String> {
    let (l, _, s) = lu(a)?;
    Ok((0..l.len()).map(|k| l[k][k]).product::<f64>() * s)
}
/// Solves a·x = b for each column of b.
pub fn solve(a: &Mat, b: &Mat) -> Result<Mat, String> {
    let (l, order, _) = lu(a)?;
    let n = l.len();
    if b.len() != n { return Err(format!("The matrix has {n} rows, but the right side has {}.", b.len())); }
    let big = l.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    if (0..n).any(|k| l[k][k].abs() <= big * 1e-15) { return Err("The matrix is singular: it has no inverse, and the equations no single answer.".into()); }
    let mut x: Mat = order.iter().map(|&k| b[k].clone()).collect();
    for c in 0..size(b).1 {
        for i in 0..n { x[i][c] -= (0..i).map(|j| l[i][j] * x[j][c]).sum::<f64>(); }
        for i in (0..n).rev() { x[i][c] = (x[i][c] - (i + 1..n).map(|j| l[i][j] * x[j][c]).sum::<f64>()) / l[i][i]; }
    }
    Ok(x)
}
pub fn cholesky(a: &Mat) -> Result<Mat, String> {
    let n = square(a)?;
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let v = a[i][j] - dot(&l[i][..j], &l[j][..j]);
            if i == j {
                if v <= 0.0 { return Err("This works only for a symmetric matrix that is positive definite.".into()); }
                l[i][i] = v.sqrt();
            } else { l[i][j] = v / l[j][j]; }
        }
    }
    Ok(l)
}
/// Gram and Schmidt, twice for precision: a = q·r, with as many columns in q as in a.
pub fn qr(a: &Mat) -> Result<(Mat, Mat), String> {
    even(a)?;
    let (m, n) = size(a);
    if m < n { return Err("QR needs at least as many rows as columns.".into()); }
    let (mut q, mut r) = (flip(a), vec![vec![0.0; n]; n]);
    for k in 0..n {
        for _ in 0..2 {
            for j in 0..k {
                let f = dot(&q[j], &q[k]);
                r[j][k] += f;
                let qj = q[j].clone();
                q[k].iter_mut().zip(&qj).for_each(|(a, b)| *a -= f * b);
            }
        }
        let len = dot(&q[k], &q[k]).sqrt();
        r[k][k] = len;
        if len > 0.0 { q[k].iter_mut().for_each(|v| *v /= len); }
    }
    Ok((flip(&q), r))
}
/// Eigenvalues, largest first, and vectors as columns, of a symmetric matrix (Jacobi).
pub fn eigen(a: &Mat) -> Result<(Vec<f64>, Mat), String> {
    let n = square(a)?;
    let big = a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    if (0..n).any(|i| (0..i).any(|j| (a[i][j] - a[j][i]).abs() > 1e-9 * big)) { return Err("This works only for a symmetric matrix. For others, use Eigenvalues of Any Matrix.".into()); }
    let (mut a, mut v) = (a.clone(), unit(n));
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off <= (1e-17 * big).powi(2) { break; }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q] == 0.0 { continue; }
                let h = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = if h == 0.0 { 1.0 } else { h.signum() / (h.abs() + (h * h + 1.0).sqrt()) };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n { let (x, y) = (a[k][p], a[k][q]); a[k][p] = c * x - s * y; a[k][q] = s * x + c * y; }
                for k in 0..n { let (x, y) = (a[p][k], a[q][k]); a[p][k] = c * x - s * y; a[q][k] = s * x + c * y; }
                for r in v.iter_mut() { let (x, y) = (r[p], r[q]); r[p] = c * x - s * y; r[q] = s * x + c * y; }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| a[j][j].total_cmp(&a[i][i]));
    Ok((order.iter().map(|&k| a[k][k]).collect(), v.iter().map(|r| order.iter().map(|&k| r[k]).collect()).collect()))
}
/// The coefficients of the characteristic polynomial, lowest first (Faddeev and Le Verrier).
pub fn characteristic(a: &Mat) -> Result<Vec<f64>, String> {
    let n = square(a)?;
    let (mut c, mut m) = (vec![0.0; n + 1], unit(n));
    c[n] = 1.0;
    for k in 1..=n {
        let am = times(a, &m)?;
        c[n - k] = -(0..n).map(|i| am[i][i]).sum::<f64>() / k as f64;
        m = am;
        for i in 0..n { m[i][i] += c[n - k]; }
    }
    Ok(c)
}
/// a = u·diag(s)·vᵀ, largest first (one-sided Jacobi).
pub fn svd(a: &Mat) -> Result<(Mat, Vec<f64>, Mat), String> {
    even(a)?;
    let (m, n) = size(a);
    if m < n {
        let (u, s, v) = svd(&flip(a))?;
        return Ok((v, s, u));
    }
    let (mut u, mut v) = (flip(a), unit(n));
    for _ in 0..100 {
        let mut worst = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                let (x, y, z) = (dot(&u[p], &u[p]), dot(&u[q], &u[q]), dot(&u[p], &u[q]));
                if z == 0.0 || x * y == 0.0 { continue; }
                worst = worst.max(z.abs() / (x * y).sqrt());
                let h = (y - x) / (2.0 * z);
                let t = if h == 0.0 { 1.0 } else { h.signum() / (h.abs() + (h * h + 1.0).sqrt()) };
                let c = 1.0 / (t * t + 1.0).sqrt();
                for w in [&mut u, &mut v] {
                    let (a, b) = w.split_at_mut(q);
                    for (x, y) in a[p].iter_mut().zip(b[0].iter_mut()) { (*x, *y) = (c * *x - t * c * *y, t * c * *x + c * *y); }
                }
            }
        }
        if worst < 1e-15 { break; }
    }
    let s: Vec<f64> = u.iter().map(|c| dot(c, c).sqrt()).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| s[j].total_cmp(&s[i]));
    let left: Mat = order.iter().map(|&k| u[k].iter().map(|x| if s[k] > 0.0 { x / s[k] } else { 0.0 }).collect()).collect();
    let right: Mat = order.iter().map(|&k| v[k].clone()).collect();
    Ok((flip(&left), order.iter().map(|&k| s[k]).collect(), flip(&right)))
}
fn least(s: &[f64], a: &Mat) -> f64 { s.first().copied().unwrap_or(0.0) * a.len().max(size(a).1) as f64 * 2.3e-16 }
pub fn rank(a: &Mat) -> Result<usize, String> {
    let s = svd(a)?.1;
    Ok(s.iter().filter(|v| **v > least(&s, a)).count())
}
pub fn pseudo(a: &Mat) -> Result<Mat, String> {
    let (u, s, v) = svd(a)?;
    let small = least(&s, a);
    let vs: Mat = v.iter().map(|r| r.iter().zip(&s).map(|(x, s)| if *s > small { x / s } else { 0.0 }).collect()).collect();
    times(&vs, &flip(&u))
}
/// e to the power of a matrix: halved until small, a series, then squared back.
pub fn exp(a: &Mat) -> Result<Mat, String> {
    let n = square(a)?;
    let big = a.iter().map(|r| r.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max);
    if !big.is_finite() || big > 700.0 { return Err("The matrix is too large for its exponential.".into()); }
    let halves = if big > 0.5 { (big / 0.5).log2().ceil() as i32 } else { 0 };
    let a: Mat = a.iter().map(|r| r.iter().map(|v| v / 2f64.powi(halves)).collect()).collect();
    let (mut sum, mut term) = (unit(n), unit(n));
    for k in 1..20 {
        term = times(&term, &a)?;
        for i in 0..n { for j in 0..n { term[i][j] /= k as f64; sum[i][j] += term[i][j]; } }
    }
    for _ in 0..halves { sum = times(&sum, &sum)?; }
    Ok(sum)
}
