//! Performance benchmarks for the public Luhn API.
//!
//! Compare string-based and byte-based operations, including the
//! overhead of validating UTF-8 before processing digit sequences.

use std::hint::black_box;
use std::str;
use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

use luhncalc::{
    analyze, analyze_bytes, calculate_check_digit, calculate_check_digit_bytes, validate,
    validate_bytes,
};

/// Input lengths covering common use cases and block boundaries.
const INPUT_LENGTHS: [usize; 11] = [
    1, 10, 16, 19, 29, 256, 4_095, 4_096, 4_097, 65_536, 1_000_000,
];

/// Number of samples collected for each benchmark.
const SAMPLE_SIZE: usize = 100;

/// Warm-up duration before collecting measurements.
const WARM_UP_TIME: Duration = Duration::from_secs(2);

/// Default measurement duration for regular inputs.
const MEASUREMENT_TIME: Duration = Duration::from_secs(5);

/// Extended measurement duration for large inputs.
const LARGE_INPUT_MEASUREMENT_TIME: Duration = Duration::from_secs(10);

/// Minimum input length in bytes requiring extended measurement time.
const LARGE_INPUT_THRESHOLD: usize = 1_000_000;

/// Return the measurement duration appropriate for the input length.
///
/// Large inputs require additional time to collect the configured
/// number of samples without reducing statistical accuracy.
fn measurement_duration(length: usize) -> Duration {
    if length >= LARGE_INPUT_THRESHOLD {
        LARGE_INPUT_MEASUREMENT_TIME
    } else {
        MEASUREMENT_TIME
    }
}

/// Generate a deterministic sequence of ASCII digits.
///
/// Input generation takes place outside the measured operation.
fn generate_sequence(length: usize) -> String {
    "1234567890".chars().cycle().take(length).collect()
}

/// Benchmark an operation accepting a string slice.
///
/// The operation is measured independently for each input length.
fn benchmark_string_operation<T>(c: &mut Criterion, name: &str, operation: impl Fn(&str) -> T) {
    let mut group = c.benchmark_group(name);

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.measurement_time(measurement_duration(length));
        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_str(),
            |b, input| {
                b.iter(|| operation(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark an operation accepting a byte slice.
///
/// Conversion to a byte slice takes place outside the measured operation.
fn benchmark_byte_operation<T>(c: &mut Criterion, name: &str, operation: impl Fn(&[u8]) -> T) {
    let mut group = c.benchmark_group(name);

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.measurement_time(measurement_duration(length));
        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_bytes(),
            |b, input| {
                b.iter(|| operation(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark the string-based API.
fn benchmark_string_api(c: &mut Criterion) {
    benchmark_string_operation(c, "validate", validate);

    benchmark_string_operation(c, "calculate_check_digit", calculate_check_digit);

    benchmark_string_operation(c, "analyze", analyze);
}

/// Benchmark the byte-based API.
fn benchmark_byte_api(c: &mut Criterion) {
    benchmark_byte_operation(c, "validate_bytes", validate_bytes);

    benchmark_byte_operation(
        c,
        "calculate_check_digit_bytes",
        calculate_check_digit_bytes,
    );

    benchmark_byte_operation(c, "analyze_bytes", analyze_bytes);
}

/// Measure the isolated cost of UTF-8 validation.
///
/// This benchmark establishes the overhead of converting an existing
/// byte slice into a validated string slice.
fn benchmark_from_utf8(c: &mut Criterion) {
    let mut group = c.benchmark_group("from_utf8");

    for length in INPUT_LENGTHS {
        let sequence = generate_sequence(length);

        group.measurement_time(measurement_duration(length));
        group.throughput(Throughput::Bytes(length as u64));

        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            sequence.as_bytes(),
            |b, input| {
                b.iter(|| str::from_utf8(black_box(input)));
            },
        );
    }

    group.finish();
}

/// Benchmark UTF-8 validation followed by a string-based Luhn operation.
///
/// UTF-8 validation deliberately takes place inside the measured
/// operation to represent processing data from a byte buffer.
fn benchmark_utf8_conversion(c: &mut Criterion) {
    benchmark_byte_operation(c, "from_utf8_validate", |input| {
        let sequence = str::from_utf8(input).expect("Expected valid ASCII digits");

        validate(sequence)
    });

    benchmark_byte_operation(c, "from_utf8_calculate_check_digit", |input| {
        let sequence = str::from_utf8(input).expect("Expected valid ASCII digits");

        calculate_check_digit(sequence)
    });

    benchmark_byte_operation(c, "from_utf8_analyze", |input| {
        let sequence = str::from_utf8(input).expect("Expected valid ASCII digits");

        analyze(sequence)
    });
}

/// Benchmark rejection of malformed string input.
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

/// Benchmark rejection of malformed byte input.
///
/// Include invalid UTF-8, embedded null bytes and raw numeric values
/// that cannot represent ASCII digit sequences.
fn benchmark_invalid_bytes(c: &mut Criterion) {
    let mut group = c.benchmark_group("invalid_bytes");

    let sequence = generate_sequence(4_096).into_bytes();

    let mut invalid_start = sequence.clone();
    invalid_start.insert(0, b'x');

    let mut invalid_middle = sequence.clone();
    invalid_middle.insert(2_048, b'x');

    let mut invalid_end = sequence.clone();
    invalid_end.push(b'x');

    group.bench_function("empty", |b| {
        b.iter(|| analyze_bytes(black_box(b"")));
    });

    group.bench_function("invalid_start", |b| {
        b.iter(|| analyze_bytes(black_box(invalid_start.as_slice())));
    });

    group.bench_function("invalid_middle", |b| {
        b.iter(|| analyze_bytes(black_box(invalid_middle.as_slice())));
    });

    group.bench_function("invalid_end", |b| {
        b.iter(|| analyze_bytes(black_box(invalid_end.as_slice())));
    });

    group.bench_function("non_ascii", |b| {
        b.iter(|| analyze_bytes(black_box("１２３４５６７８９０".as_bytes())));
    });

    group.bench_function("invalid_utf8", |b| {
        b.iter(|| analyze_bytes(black_box(b"12345\xff67890")));
    });

    group.bench_function("null_byte", |b| {
        b.iter(|| analyze_bytes(black_box(b"12345\x0067890")));
    });

    group.bench_function("raw_digits", |b| {
        b.iter(|| analyze_bytes(black_box(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 0])));
    });

    group.finish();
}

/// Configure default benchmark sampling and measurement durations.
///
/// Individual benchmarks may override the measurement duration
/// depending on the input length.
fn criterion_config() -> Criterion {
    Criterion::default()
        .sample_size(SAMPLE_SIZE)
        .warm_up_time(WARM_UP_TIME)
        .measurement_time(MEASUREMENT_TIME)
}

criterion_group! {
    name = benchmarks;
    config = criterion_config();
    targets =
        benchmark_string_api,
        benchmark_byte_api,
        benchmark_from_utf8,
        benchmark_utf8_conversion,
        benchmark_invalid_input,
        benchmark_invalid_bytes
}

criterion_main!(benchmarks);
