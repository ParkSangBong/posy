//! 데스크톱 GPU가 지금 사진을 만들 여유가 있는지 본다.
//! 사용자가 같은 GPU를 다른 일에 쓰면 VRAM이 모자라 사진이 실패하거나 그 프로그램이 끊기므로,
//! 남은 VRAM이 적으면 작업을 가져가지 않고 기다린다.

/// `nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits` 출력에서
/// 첫 번째 GPU(ComfyUI가 쓰는 GPU 0)의 남은 VRAM(MiB)을 읽는다. 읽을 수 없으면 None
// Option<u64>: 값이 있을 수도(Some) 없을 수도(None) 있다. Rust는 null 대신 이것으로 "없음"을 나타낸다
pub fn parse_free_mib(output: &str) -> Option<u64> {
    // lines()는 \n으로 나누고 남은 \r은 trim()이 지운다. parse::<u64>()는 Result를 주고, .ok()로 Option이 된다
    output.lines().next()?.trim().parse::<u64>().ok()
}

/// nvidia-smi를 실행해 남은 VRAM(MiB)을 읽는다. 실행하지 못하거나 읽을 수 없으면 None.
/// 외부 프로그램을 부르는 몇 줄이라 단위 테스트하지 않고, 데스크톱 워커 로그로 확인한다
pub fn read_free_mib() -> Option<u64> {
    // std::process::Command: 다른 프로그램을 실행하고 끝날 때까지 기다린다. 약 0.1초라 비동기 루프를 막아도 괜찮다
    let output = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.free", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    // from_utf8_lossy: 바이트를 글자로. 깨진 바이트가 있어도 실패하지 않고 �로 바꾼다
    parse_free_mib(&String::from_utf8_lossy(&output.stdout))
}

/// 사진을 만들려면 남아 있어야 하는 VRAM. Qwen이 약 5GB를 쓰고 1GB를 여유로 둔다.
/// FLUX 3은 넉넉할 때 다른 프로그램까지 합쳐 최대 약 7.3GB를 썼다. 6GB만 남았을 때는 아직 재지 않았다(ADR-0025)
pub const MIN_FREE_MIB: u64 = 6 * 1024;

/// 추천을 하려면 남아 있어야 하는 VRAM. qwen3-vl:8b-instruct가 약 6.5GB를 썼다(2026-12-17 측정, 최대 7,323MiB − 기본 758MiB). 여유를 조금 더한다
pub const RECOMMEND_MIN_FREE_MIB: u64 = 6_800;

/// 남은 VRAM이 `min` 이상이면 작업을 가져가도 된다. 읽을 수 없으면(None) 안전하게 쉰다
pub fn can_work(free: Option<u64>, min: u64) -> bool {
    // is_some_and: Some이고 조건도 맞을 때만 true. None이면 조건을 보지 않고 false
    free.is_some_and(|f| f >= min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_free_memory_of_one_gpu() {
        assert_eq!(parse_free_mib("7466\n"), Some(7466));
    }

    #[test]
    fn windows_line_endings_and_spaces_are_ignored() {
        assert_eq!(parse_free_mib("  7466 \r\n"), Some(7466));
    }

    #[test]
    fn with_several_gpus_the_first_one_counts() {
        assert_eq!(parse_free_mib("1024\n7466\n"), Some(1024));
    }

    #[test]
    fn zero_free_memory_is_still_a_reading() {
        assert_eq!(parse_free_mib("0\n"), Some(0));
    }

    #[test]
    fn anything_unreadable_is_none() {
        for output in [
            "",
            "\n",
            "[N/A]\n",
            "7466 MiB\n",
            "-1\n",
            "No devices were found\n",
        ] {
            assert_eq!(parse_free_mib(output), None, "output={output:?}");
        }
    }

    #[test]
    fn unknown_free_memory_means_wait() {
        assert!(!can_work(None, MIN_FREE_MIB));
    }

    #[test]
    fn just_under_the_minimum_means_wait() {
        assert!(!can_work(Some(MIN_FREE_MIB - 1), MIN_FREE_MIB));
    }

    #[test]
    fn exactly_the_minimum_means_work() {
        assert!(can_work(Some(MIN_FREE_MIB), MIN_FREE_MIB));
    }

    #[test]
    fn plenty_of_memory_means_work() {
        // 다른 프로그램을 끈 데스크톱에서 잰 값: 8192 - 725
        assert!(can_work(Some(7467), MIN_FREE_MIB));
    }

    #[test]
    fn while_another_program_uses_the_gpu_means_wait() {
        // 다른 프로그램이 GPU를 쓰는 데스크톱에서 잰 값: 8192 - 5293
        assert!(!can_work(Some(2899), MIN_FREE_MIB));
    }
}
