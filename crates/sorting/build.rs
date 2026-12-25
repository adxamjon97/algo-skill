fn main() {
    println!("cargo:rerun-if-changed=csrc");
    cc::Build::new()
        .file("csrc/sort.c")
        .opt_level(3)
        .flag("-march=x86-64-v3")
        .flag("-std=c11")
        .warnings(true)
        .compile("labsort_c");
    cc::Build::new()
        .cpp(true)
        .file("csrc/sort.cpp")
        .opt_level(3)
        .flag("-march=x86-64-v3")
        .flag("-std=c++17")
        .cpp_link_stdlib(None)
        .compile("labsort_cpp");
    // Static libstdc++ so the binary runs on machines with an older or no libstdc++.
    let out = std::process::Command::new("g++")
        .arg("-print-file-name=libstdc++.a")
        .output()
        .expect("g++");
    let path = std::path::PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    println!(
        "cargo:rustc-link-search=native={}",
        path.parent().unwrap().display()
    );
    println!("cargo:rustc-link-lib=static=stdc++");
}
