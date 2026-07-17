use criterion::{black_box, criterion_group, criterion_main, Criterion};
use quoteforge_core::{compute_quote, QuoteAdvice};
use quoteforge_types::{OrderBook, Price, PriceLevel, Quantity, RiskLimits};

fn sample_book() -> OrderBook {
    OrderBook::new(
        vec![PriceLevel::new(
            Price::new(29_990).unwrap(),
            Quantity::new(7).unwrap(),
        )],
        vec![PriceLevel::new(
            Price::new(30_010).unwrap(),
            Quantity::new(5).unwrap(),
        )],
    )
    .unwrap()
}

fn bench_compute_quote(c: &mut Criterion) {
    let book = sample_book();
    let limits = RiskLimits::sample();
    let advice = QuoteAdvice::neutral();
    c.bench_function("compute_quote", |b| {
        b.iter(|| {
            compute_quote(
                black_box(&book),
                black_box(12),
                black_box(&limits),
                black_box(&advice),
                black_box(1),
            )
        });
    });
}

fn bench_microprice(c: &mut Criterion) {
    let book = sample_book();
    c.bench_function("microprice_ticks", |b| {
        b.iter(|| black_box(&book).microprice_ticks());
    });
}

criterion_group!(benches, bench_compute_quote, bench_microprice);
criterion_main!(benches);
