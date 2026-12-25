//! Lists which apps are ready and their models. Asks no model anything.

fn main() {
    for info in md_online::apps() {
        println!("{:?}: {:?}", info.app, info.state);
        for model in info.models {
            println!("  {} ({})", model.name, model.id);
        }
    }
}
