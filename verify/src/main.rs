use std::{env, fs, io::Read, path::PathBuf};
fn main() {
    let mut args = env::args_os().skip(1);
    let dll = PathBuf::from(args.next().expect("mod DLL path"));
    assert!(viper_loader::is_mod_name(
        dll.file_name().unwrap().to_str().unwrap()
    ));
    viper_loader::check_mod_file(&fs::read(&dll).unwrap()).expect("VIper mod validation");
    println!("Passed VIper mod checks for {}", dll.display());
    for name in ["viper_asi.dll", "viper_core.dll"] {
        let path = PathBuf::from(args.next().expect("loader DLL path"));
        assert_eq!(path.file_name().unwrap(), name);
        let bytes = fs::read(&path).unwrap();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let pe = word(0x3c) as usize;
        assert_eq!(word(pe), 0x4550, "{name} missing PE header");
        assert_eq!(word(pe + 4) & 0xffff, 0x8664, "{name} must be x64");
        let opt = pe + 24;
        let entry = word(opt + 16);
        assert!(
            entry > 0 && entry < word(opt + 56),
            "{name} needs a Windows entry point"
        );
        println!("{name} Windows entry point {entry:#x}");
    }
    if let Some(game) = args.next() {
        let mut header = [0; 4096];
        fs::File::open(game)
            .unwrap()
            .read_exact(&mut header)
            .unwrap();
        assert!(
            viper_loader::header_matches(&viper_layout::game::SUPPORTED, &header),
            "Unsupported game header"
        );
        println!("Local game header matches VIper target");
    }
}
