pub fn compile(base:&str){
    let dir=format!("{base}/blood");
    let out=std::env::var("OUT_DIR").unwrap();
    for file in ["compile.sh","normalize.py","engine.blood","slicer.blood","route.blood","motion.blood","split.blood","digest.blood","plan.blood","shape.blood","mend.blood","paint.blood","neck.blood","pose.blood","build.rs"]{
     println!("cargo:rerun-if-changed={dir}/{file}");
    }
    println!("cargo:rerun-if-env-changed=BLOODC");
    assert!(std::process::Command::new(format!("{dir}/compile.sh")).arg(&out).status().unwrap().success(),"Blood compilation failed");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=vigblood");
}
