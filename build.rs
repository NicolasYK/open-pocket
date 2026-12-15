fn main() {
    println!("cargo:rerun-if-env-changed=POCKET_XKB");
    #[cfg(target_os = "linux")]
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rerun-if-changed=scripts/build-xkb.sh");
        let dir = std::env::var_os("POCKET_XKB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let out =
                    std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("keyboard");
                let status = std::process::Command::new("bash")
                    .arg("scripts/build-xkb.sh")
                    .arg(&out)
                    .status()
                    .expect("Falha ao executar o Bash");
                assert!(
                    status.success(),
                    "Falha ao compilar as bibliotecas de teclado para Ubuntu"
                );
                out.join("build")
            });
        println!("cargo:rustc-link-search=native={}", dir.display());
        println!("cargo:rustc-link-lib=static=xcb-xkb");
    }
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/pocket.ico");
        println!("cargo:rerun-if-changed=assets/pocket.rc");
        embed_resource::compile("assets/pocket.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Falha ao incorporar o ícone do Open Pocket");
    }
}
