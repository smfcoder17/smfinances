// Pas de console sous Windows en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `smfinances --verifier <dossier> <rapport.txt>` : contrôle des relevés sans rien importer
    // et sans écrire aucune donnée (seulement des états et des nombres de lignes).
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--verifier") {
        let (Some(dir), Some(out)) = (args.get(2), args.get(3)) else {
            std::process::exit(2);
        };
        let code = match smfinances_lib::verify(std::path::Path::new(dir), std::path::Path::new(out)) {
            Ok(()) => 0,
            Err(_) => 1,
        };
        std::process::exit(code);
    }
    smfinances_lib::run()
}
