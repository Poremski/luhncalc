//! Performance benchmarks for the public Luhn API.

use std::hint::black_box;
use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

use luhncalc::{analyze, calculate_check_digit, validate};

/// Input lengths covering common use cases and block boundaries.
const INPUT_LENGTHS: [usize; 11] = [
    1, 10, 16, 19, 29, 256, 4_095, 4_096, 4_097, 65_536, 1_000_000,
];

/// Generate a deterministic sequence of ASCII digits.
///
/// Input generation takes place outside the measured operation.
fn generate_sequence(length: usize) -> String {
    "1234567890".chars().cycle().take(length).collect()
}

/// Benchmark validation of digit sequences.
fn benchmark_validate(c: &mut Criterion) {
    let mut group = c.benchmark_group("validate");

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_str(),
            |b, input| {
                b.iter(|| validate(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark check digit calculation.
fn benchmark_calculate_check_digit(c: &mut Criterion) {
    let mut group = c.benchmark_group("calculate_check_digit");

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_str(),
            |b, input| {
                b.iter(|| calculate_check_digit(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark combined validation and check digit calculation.
fn benchmark_analyze(c: &mut Criterion) {
    let mut group = c.benchmark_group("analyze");

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_str(),
            |b, input| {
                b.iter(|| analyze(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark rejection of malformed input.
///
/// The algorithm processes digits from right to left, so the position
/// of an invalid character affects the amount of work performed.
fn benchmark_invalid_input(c: &mut Criterion) {
    let mut group = c.benchmark_group("invalid_input");

    let sequence = generate_sequence(4_096);

    let invalid_start = format!("x{}", sequence);
    let invalid_middle = format!("{}x{}", &sequence[..2_048], &sequence[2_048..]);
    let invalid_end = format!("{}x", sequence);

    group.bench_function("empty", |b| {
        b.iter(|| analyze(black_box("")));
    });

    group.bench_function("invalid_start", |b| {
        b.iter(|| analyze(black_box(invalid_start.as_str())));
    });

    group.bench_function("invalid_middle", |b| {
        b.iter(|| analyze(black_box(invalid_middle.as_str())));
    });

    group.bench_function("invalid_end", |b| {
        b.iter(|| analyze(black_box(invalid_end.as_str())));
    });

    group.bench_function("non_ascii", |b| {
        b.iter(|| analyze(black_box("１２３４５６７８９０")));
    });

    group.finish();
}

/// Configure benchmark sampling and measurement duration.
fn criterion_config() -> Criterion {
    Criterion::default()
        .sample_size(100)
        .warm_up_time(Duration::from_secs(2))
        .measurement_time(Duration::from_secs(5))
}

criterion_group! {
    name = benchmarks;
    config = criterion_config();
    targets =
        benchmark_validate,
        benchmark_calculate_check_digit,
        benchmark_analyze,
        benchmark_invalid_input
}

criterion_main!(benchmarks);
