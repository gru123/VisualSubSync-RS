// FFmpeg uses carriage returns for console updates and CRLF on Windows.
// A status label has room for one line, including the elapsed time.
pub fn single_line(message: &str) -> String {
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn scene_failure(vulkan: bool, detail: &str) -> &'static str {
    let lower = detail.to_ascii_lowercase();
    if !vulkan {
        "scene_detection_failed_check_diagnostics_in_the_scenes"
    } else if lower.contains("vk_khr_video_decode")
        && [
            "not support",
            "unsupported",
            "not available",
            "not found",
            "missing",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        "vulkan_decoding_unavailable_choose_scenes_detect_scenes_cpu"
    } else {
        "vulkan_scene_detection_failed_try_detecting_scenes_on"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_ffmpeg_error() {
        let detail =
            "[h264 @ 0x01] Device does not support the VK_KHR_video_decode_queue extension!\r";
        assert_eq!(
            single_line(&format!("{detail}  •  0.7 s")),
            format!("{} • 0.7 s", detail.trim())
        );
        assert!(scene_failure(true, detail).starts_with("vulkan_decoding_unavailable"));
        assert!(!scene_failure(false, detail).starts_with("vulkan_"));
        assert!(!scene_failure(true, "Failed to read file").starts_with("vulkan_decoding"));
    }
    #[test]
    fn multiline_status() {
        assert_eq!(single_line("A\r\n B\t C\rD"), "A B C D");
    }
}
