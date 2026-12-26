fn main() {
    let files = [
        "swedate", "swehouse", "swejpl", "swemmoon", "swemplan", "sweph", "swephlib", "swecl",
        "swehel",
    ];
    println!("cargo:rerun-if-changed=vendor");
    cc::Build::new()
        .files(files.map(|f| format!("vendor/{f}.c")))
        // One process-wide state on every platform, guarded by the lock in astro-core.
        .define("TLSOFF", None)
        .warnings(false)
        .compile("swe");
}
