//! 데스크톱 GPU가 지금 사진을 만들 여유가 있는지 본다.
//! 사용자가 같은 GPU로 게임을 하면 VRAM이 모자라 사진이 실패하거나 게임이 끊기므로,
//! 남은 VRAM이 적으면 작업을 가져가지 않고 기다린다.

/// `nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits` 출력에서
/// 첫 번째 GPU(ComfyUI가 쓰는 GPU 0)의 남은 VRAM(MiB)을 읽는다. 읽을 수 없으면 None
// Option<u64>: 값이 있을 수도(Some) 없을 수도(None) 있다. Rust는 null 대신 이것으로 "없음"을 나타낸다
pub fn parse_free_mib(output: &str) -> Option<u64> {
    // lines()는 \n으로 나누고 남은 \r은 trim()이 지운다. parse::<u64>()는 Result를 주고, .ok()로 Option이 된다
    output.lines().next()?.trim().parse::<u64>().ok()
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
}
