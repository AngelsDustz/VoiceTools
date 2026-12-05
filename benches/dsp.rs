use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use voicetools::dsp::{self, pitch::PitchConfig};

fn bench_analyze(c: &mut Criterion) {
    let sr = 48_000.0f32;
    let x: Vec<f32> = (0..dsp::WINDOW)
        .map(|i| (2.0 * std::f32::consts::PI * 200.0 * i as f32 / sr).sin() * 0.3)
        .collect();
    let cfg = PitchConfig::default();
    // Budget: well under HOP / sr = ~10.7 ms (target < 25%).
    c.bench_function("analyze_2048_48k", |b| {
        b.iter(|| dsp::analyze(black_box(&x), sr, &cfg))
    });
}

criterion_group!(benches, bench_analyze);
criterion_main!(benches);
