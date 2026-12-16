//! 統計と目盛り(Python 版 charts.py の quantile・nice_step・ticks と statistics の代わり)。

use std::cmp::Ordering;

use super::fmt::round_to;

/// 分位点(直線補間。Python 版の quantile と同じ式)。xs は空でないこと。
pub fn quantile(xs: &[f64], q: f64) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    if v.len() == 1 {
        return v[0];
    }
    let pos = (v.len() - 1) as f64 * q;
    let lo = pos as usize;
    let hi = (lo + 1).min(v.len() - 1);
    v[lo] + (v[hi] - v[lo]) * (pos - lo as f64)
}

/// statistics.median。偶数個のときは中央の 2 つの平均(Python と同じ式 (a + b) / 2)。
pub fn median(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Python の sum()(浮動小数)と同じ和。CPython 3.12 以降は Neumaier の補正付きで足すので、普通の和と末尾が違う。
/// 空なら 0。整数の数え上げ(sum(… for … if …))には使わない(整数の和は普通に足せばよい)。
pub fn py_sum(xs: impl IntoIterator<Item = f64>) -> f64 {
    let (mut f, mut c) = (0.0f64, 0.0f64);
    for x in xs {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// statistics.mean(Python 版)。値を分数で正確に足してから n で割り、最も近い double にする。
/// 普通の和 ÷ n とは末尾のビットが違うことがあり、並び順の同点の判定に効くので、この式を使う。
pub fn mean_exact(xs: &[f64]) -> f64 {
    assert!(!xs.is_empty(), "平均は 1 つ以上の値で");
    let parts: Vec<(bool, u64, i64)> = xs.iter().filter(|x| **x != 0.0).map(|&x| decompose(x)).collect();
    let Some(emin) = parts.iter().map(|p| p.2).min() else { return 0.0 };
    let (mut pos, mut neg) = (Big::default(), Big::default());
    for &(negative, m, e) in &parts {
        let v = Big::from_u64(m).shl((e - emin) as u64);
        if negative {
            neg.add_assign(&v);
        } else {
            pos.add_assign(&v);
        }
    }
    let (negative, diff) = if pos.cmp_big(&neg) == Ordering::Less { (true, neg.sub(&pos)) } else { (false, pos.sub(&neg)) };
    if diff.is_zero() {
        return 0.0;
    }
    let q = diff.div_round_to_f64(xs.len() as u32, emin);
    if negative {
        -q
    } else {
        q
    }
}

/// x = ±m × 2^e(m は 53 ビット以内の整数)。
fn decompose(x: f64) -> (bool, u64, i64) {
    let bits = x.to_bits();
    let negative = bits >> 63 == 1;
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let frac = bits & ((1u64 << 52) - 1);
    if exp == 0 {
        (negative, frac, -1074)
    } else {
        (negative, frac | (1u64 << 52), exp - 1075)
    }
}

/// 2 の累乗を掛ける(範囲内なら正確)。
fn ldexp(mut x: f64, mut e: i64) -> f64 {
    while e > 1000 {
        x *= 2f64.powi(1000);
        e -= 1000;
    }
    while e < -1000 {
        x *= 2f64.powi(-1000);
        e += 1000;
    }
    x * 2f64.powi(e as i32)
}

/// 非負の多倍長整数(下の桁から 32 ビットずつ)。mean_exact の正確な合計と割り算だけに使う。
#[derive(Clone, Default, Debug, PartialEq)]
struct Big(Vec<u32>);

impl Big {
    fn from_u64(v: u64) -> Big {
        let mut b = Big(vec![v as u32, (v >> 32) as u32]);
        b.trim();
        b
    }

    /// 上の 0 の桁を取る。
    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn bit_len(&self) -> u64 {
        match self.0.last() {
            None => 0,
            Some(&top) => (self.0.len() as u64 - 1) * 32 + (32 - u64::from(top.leading_zeros())),
        }
    }

    fn shl(&self, bits: u64) -> Big {
        if self.is_zero() {
            return Big::default();
        }
        let (limbs, bits) = ((bits / 32) as usize, (bits % 32) as u32);
        let mut out = vec![0u32; limbs];
        let mut carry = 0u32;
        for &d in &self.0 {
            if bits == 0 {
                out.push(d);
            } else {
                out.push((d << bits) | carry);
                carry = d >> (32 - bits);
            }
        }
        if carry != 0 {
            out.push(carry);
        }
        let mut b = Big(out);
        b.trim();
        b
    }

    fn shr(&self, bits: u64) -> Big {
        let (limbs, bits) = ((bits / 32) as usize, (bits % 32) as u32);
        if limbs >= self.0.len() {
            return Big::default();
        }
        let src = &self.0[limbs..];
        let out: Vec<u32> = (0..src.len())
            .map(|i| {
                let lo = src[i] >> bits;
                let hi = if bits > 0 && i + 1 < src.len() { src[i + 1] << (32 - bits) } else { 0 };
                lo | hi
            })
            .collect();
        let mut b = Big(out);
        b.trim();
        b
    }

    /// 下から k ビットの中に 1 があるか。
    fn low_bits_nonzero(&self, k: u64) -> bool {
        let (limbs, bits) = ((k / 32) as usize, (k % 32) as u32);
        self.0.iter().take(limbs).any(|&d| d != 0)
            || (bits > 0 && self.0.get(limbs).is_some_and(|&d| d & ((1u32 << bits) - 1) != 0))
    }

    fn add_assign(&mut self, other: &Big) {
        let n = self.0.len().max(other.0.len());
        self.0.resize(n, 0);
        let mut carry = 0u64;
        for (i, d) in self.0.iter_mut().enumerate() {
            let s = u64::from(*d) + u64::from(other.0.get(i).copied().unwrap_or(0)) + carry;
            *d = s as u32;
            carry = s >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
    }

    /// self − other(self ≥ other のとき)。
    fn sub(&self, other: &Big) -> Big {
        let mut out = self.0.clone();
        let mut borrow = 0i64;
        for (i, d) in out.iter_mut().enumerate() {
            let v = i64::from(*d) - i64::from(other.0.get(i).copied().unwrap_or(0)) - borrow;
            borrow = i64::from(v < 0);
            *d = (v + (borrow << 32)) as u32;
        }
        let mut b = Big(out);
        b.trim();
        b
    }

    fn cmp_big(&self, other: &Big) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    /// (商, 余り)。d は 1 以上。
    fn div_small(&self, d: u32) -> (Big, u32) {
        let mut out = vec![0u32; self.0.len()];
        let mut rem = 0u64;
        for i in (0..self.0.len()).rev() {
            let cur = (rem << 32) | u64::from(self.0[i]);
            out[i] = (cur / u64::from(d)) as u32;
            rem = cur % u64::from(d);
        }
        let mut b = Big(out);
        b.trim();
        (b, rem as u32)
    }

    /// (self ÷ d) × 2^e を、最も近い double にする(同じ距離のときは偶数へ)。
    fn div_round_to_f64(&self, d: u32, e: i64) -> f64 {
        let d_bits = i64::from(32 - d.leading_zeros());
        // 商が 56〜57 ビットになるように 2 の累乗を掛けてから割る(右に出る分は残りの有無で覚える)
        let s = 56 + d_bits - self.bit_len() as i64;
        let (q, rem) = if s >= 0 { self.shl(s as u64).div_small(d) } else { self.div_small(d) };
        let (q, low_nonzero) = if s < 0 {
            let k = (-s) as u64;
            (q.shr(k), q.low_bits_nonzero(k))
        } else {
            (q, false)
        };
        let sticky = rem != 0 || low_nonzero;
        let v = q.0.iter().rev().fold(0u64, |acc, &d| (acc << 32) | u64::from(d));
        let mut shift = 64 - i64::from(v.leading_zeros()) - 53;
        let mut mant = v >> shift;
        let half = 1u64 << (shift - 1);
        let rest = v & ((1u64 << shift) - 1);
        if rest > half || (rest == half && (sticky || (mant & 1) == 1)) {
            mant += 1;
            if mant == 1u64 << 53 {
                mant >>= 1;
                shift += 1;
            }
        }
        ldexp(mant as f64, shift - s + e)
    }
}

/// 目盛りの間隔(見やすい数の候補から、target 個以下になる最初のもの)。
pub fn nice_step(span: f64, target: f64) -> f64 {
    const STEPS: [f64; 15] = [0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 2.5, 5.0, 10.0, 15.0, 20.0, 30.0, 60.0, 120.0, 300.0];
    STEPS.into_iter().find(|s| span / s <= target).unwrap_or(600.0)
}

/// lo〜hi の目盛り(round(v, 6) した値)。Python 版の ticks と同じ。
pub fn ticks(lo: f64, hi: f64, target: f64) -> Vec<f64> {
    let step = nice_step(hi - lo, target);
    let mut v = (lo / step) as i64 as f64 * step;
    let mut out = Vec::new();
    while v <= hi + 1e-9 {
        if v >= lo - 1e-9 {
            out.push(round_to(v, 6));
        }
        v += step;
    }
    out
}

/// 同じ値が最も多い値(同数なら先に出てきた値)。statistics.mode と同じ。
pub fn mode(xs: &[usize]) -> Option<usize> {
    first_mode(xs)
}

/// statistics.mode(Python 版): 一番多い値。同じ数なら先に出てきた値(Counter.most_common の順)。空なら None。
pub fn first_mode<T: PartialEq + Clone>(items: &[T]) -> Option<T> {
    let mut counts: Vec<(&T, usize)> = Vec::new();
    for it in items {
        match counts.iter_mut().find(|(v, _)| *v == it) {
            Some((_, n)) => *n += 1,
            None => counts.push((it, 1)),
        }
    }
    let mut best: Option<(&T, usize)> = None;
    for (v, n) in counts {
        if best.is_none_or(|(_, bn)| n > bn) {
            best = Some((v, n));
        }
    }
    best.map(|(v, _)| v.clone())
}

/// 先頭から見て最初の最大(Python の max と同じ。Rust の max_by_key は最後を返すので使わない)。
pub fn first_max_by<T, K: PartialOrd>(items: &[T], key: impl Fn(&T) -> K) -> Option<&T> {
    let mut best: Option<(&T, K)> = None;
    for it in items {
        let k = key(it);
        if best.as_ref().is_none_or(|(_, bk)| k > *bk) {
            best = Some((it, k));
        }
    }
    best.map(|(it, _)| it)
}

/// 先頭から見て最初の最小(Python の min と同じ)。
pub fn first_min_by<T, K: PartialOrd>(items: &[T], key: impl Fn(&T) -> K) -> Option<&T> {
    let mut best: Option<(&T, K)> = None;
    for it in items {
        let k = key(it);
        if best.as_ref().is_none_or(|(_, bk)| k < *bk) {
            best = Some((it, k));
        }
    }
    best.map(|(it, _)| it)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 並べ替えが NaN で panic しない(total_cmp の順。有限の値は今までと同じ順)。
    #[test]
    fn sorting_with_nan_does_not_panic() {
        let _ = median(&[3.0, f64::NAN, 1.0]);
        let _ = quantile(&[3.0, f64::NAN, 1.0, 2.0], 0.5);
    }

    #[test]
    fn quantile_and_median() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.25), 1.75);
        assert_eq!(quantile(&[5.0], 0.9), 5.0);
    }

    #[test]
    fn ticks_match_python() {
        assert_eq!(ticks(0.0, 10.0, 5.0), vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(nice_step(3.0, 5.0), 1.0); // 3 / 0.5 = 6 > 5 なので 1
    }

    #[test]
    fn mode_and_first_extremes_keep_python_order() {
        assert_eq!(mode(&[4, 3, 3, 4]), Some(4)); // 同数は先に出た 4
        assert_eq!(mode(&[3, 4, 4]), Some(4));
        let xs = [(1, 5.0), (2, 5.0), (3, 1.0), (4, 1.0)];
        assert_eq!(first_max_by(&xs, |x| x.1).map(|x| x.0), Some(1));
        assert_eq!(first_min_by(&xs, |x| x.1).map(|x| x.0), Some(3));
    }
}

#[cfg(test)]
mod mean_tests {
    use super::*;

    /// Python の statistics.mean の結果(repr)。普通の和 ÷ n とは違う値がある([0.1, 0.2, 0.3] は 0.2)。
    #[test]
    fn mean_exact_matches_python_statistics_mean() {
        assert_eq!(mean_exact(&[0.1, 0.2, 0.3]), 0.2);
        assert_eq!(mean_exact(&[1.0, 1e-17, 1.0, -1e-17]), 0.5);
        assert_eq!(mean_exact(&[0.7, 0.1, 0.3, 0.9, 1.1, 0.33]), 0.571_666_666_666_666_7);
        assert_eq!(mean_exact(&[1.1, 2.2, 3.3, 4.4]), 2.75);
        assert_eq!(mean_exact(&[0.123_456_789_012_345, 0.987_654_321_098_765, 1.5, 2.0 / 3.0]), 0.819_444_444_194_444_2);
        assert_eq!(mean_exact(&[1.0, 1.0, 1.0, 0.5]), 0.875);
        assert_eq!(mean_exact(&[0.0, 0.0]), 0.0);
        assert_eq!(mean_exact(&[-2.5, 0.5]), -1.0);
    }

    /// 大きい値と小さい値が打ち消し合う和でも、正確に足す(普通の和なら 1.0 が消える)
    /// Python の sum() は浮動小数を補正付きで足す(sum([0.1]*10) は 1.0)
    #[test]
    fn py_sum_is_compensated_like_python() {
        assert_eq!(py_sum([0.1; 10]), 1.0);
        assert_eq!(py_sum([1e100, 1.0, -1e100, 1.0]), 2.0);
        assert_eq!(py_sum(std::iter::empty()), 0.0);
        assert_eq!(py_sum([0.0, -0.0]), 0.0);
    }

    #[test]
    fn mode_takes_the_first_of_the_most_common() {
        assert_eq!(first_mode(&["b", "a", "a", "b"]), Some("b"));
        assert_eq!(first_mode::<&str>(&[]), None);
        assert_eq!(mode(&[3, 1, 1, 3]), Some(3));
    }

    #[test]
    fn mean_exact_keeps_small_parts_that_plain_summing_loses() {
        // Python: statistics.mean([1e16, 1.0, -1e16]) → 0.3333333333333333
        assert_eq!(mean_exact(&[1e16, 1.0, -1e16]), 0.333_333_333_333_333_3);
        // Python: statistics.mean([0.1]*7 + [0.3]) → 0.125
        assert_eq!(mean_exact(&[0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.3]), 0.125);
    }
}
