//! seed → 난수. 레이아웃의 "같은 입력 + 같은 seed → 같은 장면"을 오래 지키려고
//! 외부 라이브러리 대신 알고리즘이 고정된 SplitMix64를 직접 둔다.
//! (라이브러리는 버전이 오르면 같은 seed의 결과가 바뀔 수 있다.)

/// SplitMix64 난수 생성기. 같은 seed면 언제 어디서나 같은 수열을 낸다.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// 다음 64비트 정수
    pub fn next_u64(&mut self) -> u64 {
        // wrapping_*: 64비트를 넘으면 패닉 대신 앞자리를 버린다. 이 알고리즘은 그 동작을 전제로 한다
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// [0, 1) 범위의 실수
    pub fn next_f64(&mut self) -> f64 {
        // f64가 정확히 담을 수 있는 53비트만 써서 [0, 1)의 고른 값을 만든다
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// [lo, hi) 범위의 실수
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_splitmix64_reference_values() {
        // 공개된 SplitMix64 참조 구현의 seed 0 출력. 이 값이 바뀌면 예전 공유 링크의
        // 밑그림이 달라지므로, 알고리즘을 바꾸지 않았다는 증거로 고정해 둔다
        let mut rng = Rng::new(0);
        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_give_different_sequences() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn next_f64_stays_in_zero_to_one_and_averages_near_half() {
        let mut rng = Rng::new(7);
        let n = 10_000;
        let mut sum = 0.0;
        for _ in 0..n {
            let x = rng.next_f64();
            assert!((0.0..1.0).contains(&x), "{x}");
            sum += x;
        }
        let mean = sum / n as f64;
        assert!((mean - 0.5).abs() < 0.02, "평균 {mean}");
    }

    #[test]
    fn range_stays_inside_the_bounds() {
        let mut rng = Rng::new(3);
        for _ in 0..10_000 {
            let x = rng.range(-5.0, 5.0);
            assert!((-5.0..5.0).contains(&x), "{x}");
        }
    }
}
