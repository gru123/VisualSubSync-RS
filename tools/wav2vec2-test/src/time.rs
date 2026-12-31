pub fn stamp(t: u64) -> String {
    format!(
        "{:02}:{:02}:{:02},{:03}",
        t / 3600000,
        t / 60000 % 60,
        t / 1000 % 60,
        t % 1000
    )
}
#[cfg(test)]
mod tests {
    #[test]
    fn rollover() {
        assert_eq!(super::stamp(59999), "00:00:59,999");
        assert_eq!(super::stamp(60000), "00:01:00,000");
    }
}
