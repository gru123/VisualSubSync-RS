fn main() {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let rev = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=VSS_REV={rev}");
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    for name in ["HEAD", "packed-refs"].into_iter().chain(branch.as_deref()) {
        if let Some(path) = git(&["rev-parse", "--git-path", name]) {
            if std::path::Path::new(&path).exists() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
    if std::env::var_os("CARGO_FEATURE_GUI").is_some() {
        println!("cargo:rerun-if-changed=vendor/hunspell");
        let mut build = cc::Build::new();
        build
            .cpp(true)
            .std("c++17")
            .define("HUNSPELL_STATIC", None)
            .warnings(false);
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            build
                .flag("/utf-8")
                .flag("/EHsc")
                .define("_CRT_SECURE_NO_WARNINGS", None);
        }
        for file in [
            "vendor/hunspell/affentry.cxx",
            "vendor/hunspell/affixmgr.cxx",
            "vendor/hunspell/csutil.cxx",
            "vendor/hunspell/filemgr.cxx",
            "vendor/hunspell/hashmgr.cxx",
            "vendor/hunspell/hunspell.cxx",
            "vendor/hunspell/hunspelltrace.cxx",
            "vendor/hunspell/hunzip.cxx",
            "vendor/hunspell/phonet.cxx",
            "vendor/hunspell/replist.cxx",
            "vendor/hunspell/suggestmgr.cxx",
        ] {
            build.file(file);
        }
        build.compile("hunspell");
    }
    println!("cargo:rerun-if-changed=resources/vss.ico");
    println!("cargo:rerun-if-changed=resources/vss.rc");
    // GPUI's Windows platform loads icon resource 1 for the window class.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("resources/vss.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Cannot embed the Windows application icon");
    }
}
