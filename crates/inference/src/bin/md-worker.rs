//! Stand-alone worker for tests and benchmarks. The application uses its own
//! executable instead.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--inference-worker") => md_inference::worker_main(),
        Some("--sandbox-probe") if args.len() == 4 => {
            let address = args[2].parse().expect("address");
            let (network, write) = md_inference::sandbox_probe(address, args[3].as_ref());
            println!("network={network} write={write}");
        }
        _ => {
            eprintln!("usage: md-worker --inference-worker");
            std::process::exit(2);
        }
    }
}
