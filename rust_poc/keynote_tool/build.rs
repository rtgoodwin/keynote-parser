use std::path::PathBuf;
use std::env;

fn main() {
    // Get the project root (where Cargo.toml is)
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let proto_dir = PathBuf::from(&manifest_dir)
        .join("../../protos/versions/14.5");
    
    if !proto_dir.exists() {
        panic!("Proto directory not found: {:?}", proto_dir);
    }
    
    // Collect all .proto files
    let protos: Vec<PathBuf> = std::fs::read_dir(&proto_dir)
        .expect("Failed to read proto directory")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "proto").unwrap_or(false))
        .collect();
    
    println!("cargo:warning=Found {} proto files", protos.len());
    
    println!("cargo:rerun-if-changed=build.rs");
    for proto in &protos {
        println!("cargo:rerun-if-changed={}", proto.display());
    }
    
    // Create output directory
    let out_dir = PathBuf::from(&manifest_dir).join("src/generated");
    std::fs::create_dir_all(&out_dir).expect("Failed to create output dir");
    
    prost_build::Config::new()
        .out_dir(&out_dir)
        .compile_protos(&protos, &[&proto_dir])
        .expect("Failed to compile protos");
        
    println!("cargo:warning=Proto compilation complete!");
}
