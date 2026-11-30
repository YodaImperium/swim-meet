use criterion::{criterion_group, criterion_main, Criterion};

fn parse_bench(_c: &mut Criterion) {
    // TODO: load a fixture DSV8 file (or generate a synthetic meet), then:
    //
    // let bytes = std::fs::read("tests/fixtures/big.dsv").unwrap();
    // let options = ParseOptions::default();
    // c.bench_function("dsv8_parse", |b| {
    //     b.iter(|| Dsv8.parse(black_box(&bytes), black_box(&options)))
    // });
}

criterion_group!(benches, parse_bench);
criterion_main!(benches);
