fn main() {
    println!("cargo:rerun-if-changed=csrc");
    cc::Build::new()
        .file("csrc/astar.c")
        .opt_level(3)
        .flag("-march=x86-64-v3")
        .flag("-std=c11")
        .compile("labgraph_c");
}
