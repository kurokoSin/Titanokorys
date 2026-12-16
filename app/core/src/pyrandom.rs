//! Python の random.Random と同じ乱数(MT19937)。insights.py の弱点の幅や時間帯の幅(ブートストラップ)で使う。
//! 種は CPython と同じく、絶対値を 32 ビットずつに分けた鍵で init_by_array する(0 は鍵 [0])。
//! random() は 53 ビット、randrange(n) は getrandbits(n の桁数) の拒否サンプリング、choices() は floor(random() × n)。

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_b0df;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7fff_ffff;

/// random.Random(seed) と同じ状態を持つ乱数の源。
pub struct PyRandom {
    mt: [u32; N],
    mti: usize,
}

impl PyRandom {
    /// random.Random(seed)。seed は非負の整数(insights.py は 0 と 1 だけ使う)。
    pub fn new(seed: u64) -> Self {
        let mut key = Vec::new();
        let mut rest = seed;
        loop {
            key.push((rest & 0xffff_ffff) as u32);
            rest >>= 32;
            if rest == 0 {
                break;
            }
        }
        Self::from_key(&key)
    }

    fn from_key(key: &[u32]) -> Self {
        let mut rng = PyRandom { mt: [0; N], mti: N };
        rng.init_genrand(19_650_218);
        // init_by_array(CPython の mt19937 と同じ式)
        let (mut i, mut j) = (1usize, 0usize);
        let mut k = N.max(key.len());
        while k > 0 {
            let prev = rng.mt[i - 1];
            rng.mt[i] = (rng.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1_664_525)).wrapping_add(key[j]).wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                rng.mt[0] = rng.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        for _ in 0..N - 1 {
            let prev = rng.mt[i - 1];
            rng.mt[i] = (rng.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1_566_083_941)).wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                rng.mt[0] = rng.mt[N - 1];
                i = 1;
            }
        }
        rng.mt[0] = 0x8000_0000;
        rng
    }

    fn init_genrand(&mut self, s: u32) {
        self.mt[0] = s;
        for i in 1..N {
            let prev = self.mt[i - 1];
            self.mt[i] = 1_812_433_253u32.wrapping_mul(prev ^ (prev >> 30)).wrapping_add(i as u32);
        }
        self.mti = N;
    }

    /// 次の 32 ビットの乱数(genrand_uint32)。
    pub fn next_u32(&mut self) -> u32 {
        if self.mti >= N {
            self.generate();
        }
        let mut y = self.mt[self.mti];
        self.mti += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    fn generate(&mut self) {
        for kk in 0..N {
            let y = (self.mt[kk] & UPPER_MASK) | (self.mt[(kk + 1) % N] & LOWER_MASK);
            let mag = if y & 1 != 0 { MATRIX_A } else { 0 };
            self.mt[kk] = self.mt[(kk + M) % N] ^ (y >> 1) ^ mag;
        }
        self.mti = 0;
    }

    /// random.random(): [0, 1) の 53 ビットの小数。
    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67_108_864.0 + b) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// getrandbits(k)(1 ≤ k ≤ 32)。
    fn getrandbits(&mut self, k: u32) -> u32 {
        self.next_u32() >> (32 - k)
    }

    /// randrange(n)(n ≥ 1)= 0 以上 n 未満の整数。CPython の _randbelow_with_getrandbits と同じ。
    pub fn randrange(&mut self, n: usize) -> usize {
        assert!(n >= 1, "randrange は 1 以上");
        let k = usize::BITS - n.leading_zeros();
        loop {
            let r = self.getrandbits(k) as usize;
            if r < n {
                return r;
            }
        }
    }

    /// random.choices(population, k=k)(重みなし)。population[floor(random() × n)] を k 回。
    pub fn choices<T: Clone>(&mut self, population: &[T], k: usize) -> Vec<T> {
        let n = population.len() as f64;
        (0..k).map(|_| population[(self.random() * n).floor() as usize].clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Python: [random.Random(0).random() for _ in range(10)](repr)
    #[test]
    fn random_matches_cpython_seed_0() {
        let mut r = PyRandom::new(0);
        let want = [
            0.8444218515250481,
            0.7579544029403025,
            0.420571580830845,
            0.25891675029296335,
            0.5112747213686085,
            0.4049341374504143,
            0.7837985890347726,
            0.30331272607892745,
            0.4765969541523558,
            0.5833820394550312,
        ];
        for w in want {
            assert_eq!(r.random(), w);
        }
    }

    /// Python: [random.Random(1).random() for _ in range(10)](repr)
    #[test]
    fn random_matches_cpython_seed_1() {
        let mut r = PyRandom::new(1);
        let want = [
            0.13436424411240122,
            0.8474337369372327,
            0.763774618976614,
            0.2550690257394217,
            0.49543508709194095,
            0.4494910647887381,
            0.651592972722763,
            0.7887233511355132,
            0.0938595867742349,
            0.02834747652200631,
        ];
        for w in want {
            assert_eq!(r.random(), w);
        }
    }

    /// 鍵が 2 語以上になる種(CPython の init_by_array の鍵の分け方)
    #[test]
    fn random_matches_cpython_for_a_multi_word_seed() {
        // Python: random.Random(2**40 + 7) → 0.6137037779936511, 0.8149162973309487, 0.9450115087592873
        let mut r = PyRandom::new((1 << 40) + 7);
        assert_eq!(r.random(), 0.613_703_777_993_651_1);
        assert_eq!(r.random(), 0.814_916_297_330_948_7);
        assert_eq!(r.random(), 0.945_011_508_759_287_3);
        // Python: random.Random(12345).random() → 0.41661987254534116
        assert_eq!(PyRandom::new(12345).random(), 0.416_619_872_545_341_16);
    }

    /// Python: random.Random(0).choices(range(10), k=20)
    #[test]
    fn choices_matches_cpython() {
        let pop: Vec<u32> = (0..10).collect();
        let got = PyRandom::new(0).choices(&pop, 20);
        assert_eq!(got, vec![8, 7, 4, 2, 5, 4, 7, 3, 4, 5, 9, 5, 2, 7, 6, 2, 9, 9, 8, 9]);
        // Python: random.Random(0).choices([1.5, 2.25, 0.1], k=5) → [0.1, 0.1, 2.25, 1.5, 2.25]
        assert_eq!(PyRandom::new(0).choices(&[1.5, 2.25, 0.1], 5), vec![0.1, 0.1, 2.25, 1.5, 2.25]);
    }

    /// Python: [random.Random(0).randrange(7) for _ in range(20)](拒否サンプリングの通り)
    #[test]
    fn randrange_matches_cpython() {
        let mut r = PyRandom::new(0);
        let got: Vec<usize> = (0..20).map(|_| r.randrange(7)).collect();
        assert_eq!(got, vec![6, 3, 6, 3, 0, 2, 4, 3, 3, 6, 6, 2, 3, 2, 4, 1, 4, 1, 2, 1]);
        // Python: random.Random(1).randrange(300) を 8 回
        let mut r = PyRandom::new(1);
        let got: Vec<usize> = (0..8).map(|_| r.randrange(300)).collect();
        assert_eq!(got, vec![68, 291, 32, 130, 60, 253, 230, 241]);
        // n = 1 は 0 だけ(Python は 0 を返すまで引き直す)
        assert_eq!(PyRandom::new(0).randrange(1), 0);
    }
}
