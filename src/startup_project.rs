use std::path::PathBuf;

pub fn choose(args: impl Iterator<Item = PathBuf>, recent: Option<PathBuf>) -> Option<PathBuf> {
    args.filter(|p| {
        p.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("vssprj"))
    })
    .find_map(|p| std::path::absolute(p).ok())
    .or(recent)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_project_wins() {
        let p = PathBuf::from("Łódź 1.rs.VSSPRJ");
        let last = Some(PathBuf::from("recent.vssprj"));
        assert_eq!(
            choose([p.clone()].into_iter(), last.clone()),
            Some(std::path::absolute(p).unwrap())
        );
        assert_eq!(
            choose([PathBuf::from("--flag")].into_iter(), last.clone()),
            last
        );
    }
}
