fn main() {
    // Only the VIper plugin is entryless. Both Windows loader DLLs require DllMain.
    for arg in ["/NOENTRY", "/NODEFAULTLIB", "/DYNAMICBASE"] {
        println!("cargo:rustc-cdylib-link-arg={arg}");
    }
}
