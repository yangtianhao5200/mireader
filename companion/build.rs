use std::{env, fs, path::PathBuf};
fn main() {
    let wit = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("wit");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("bindings.rs"), format!(
        "wit_bindgen::generate!({{ path: {:?}, world: \"psys-world-v4-canopusconnect\", generate_all }});",
        wit.canonicalize().unwrap())).unwrap();
    println!("cargo:rerun-if-changed=wit");
}
