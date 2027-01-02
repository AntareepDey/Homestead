//! Simulation throughput: 48 h of 10-minute steps on the same fixed world as web.rs dev_bench.
//! `cargo run --release --example bench` (RAYON_NUM_THREADS=1 for the single-threaded figure).
fn main() {
    let mut w = homestead::sim::World::new(homestead::sim::NewGame { seed: 7, mode: 1, preset: 0, lat: 52.0, lon: 0.0, city: String::new(), start_min: ((20089 + 129) * 1440 + 9 * 60) as f64 });
    let t0 = std::time::Instant::now();
    let t = w.game_min + 48.0 * 60.0;
    w.advance_to(t, 10.0);
    println!("48 h: {:?}", t0.elapsed());
}
