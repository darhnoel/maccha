fn main() {
    if let Err(err) = mermaidrs::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
