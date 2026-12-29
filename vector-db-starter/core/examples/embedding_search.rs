use std::env;
use std::fs;
use std::path::Path;

use vector_core_starter::{
    Dataset, FlatIndex, HnswConfig, HnswIndex, Metric, Neighbor, VectorIndex, recall_at_k,
};

#[derive(Debug)]
struct Record {
    label: String,
    vector: Vec<f32>,
}

fn parse_vector(raw: &str) -> Vec<f32> {
    raw.split_whitespace()
        .map(|value| {
            value
                .parse::<f32>()
                .unwrap_or_else(|error| panic!("invalid vector value {value:?}: {error}"))
        })
        .collect()
}

fn load_records(path: &Path) -> Vec<Record> {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    let records = content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (label, vector) = line
                .split_once('\t')
                .unwrap_or_else(|| panic!("invalid record line in {}: {line}", path.display()));
            Record {
                label: label.trim().to_owned(),
                vector: parse_vector(vector),
            }
        })
        .collect::<Vec<_>>();
    assert!(!records.is_empty(), "{} has no records", path.display());
    records
}

fn load_query(path: &Path) -> (String, String, Vec<f32>) {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    let line = content
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_else(|| panic!("{} has no query", path.display()));
    let mut parts = line.splitn(3, '\t');
    let expected = parts
        .next()
        .unwrap_or_else(|| panic!("missing expected label in {}", path.display()))
        .trim()
        .to_owned();
    let query_text = parts
        .next()
        .unwrap_or_else(|| panic!("missing query text in {}", path.display()))
        .trim()
        .to_owned();
    let vector = parse_vector(
        parts
            .next()
            .unwrap_or_else(|| panic!("missing query vector in {}", path.display())),
    );
    (expected, query_text, vector)
}

fn describe(results: &[Neighbor], records: &[Record]) -> String {
    results
        .iter()
        .map(|neighbor| format!("{}={:.4}", records[neighbor.row].label, neighbor.distance))
        .collect::<Vec<_>>()
        .join(", ")
}

fn run_case(name: &str, directory: &Path) {
    let records = load_records(&directory.join(format!("{name}_records.tsv")));
    let (expected, query_text, query_vector) =
        load_query(&directory.join(format!("{name}_query.tsv")));
    let vectors = records
        .iter()
        .map(|record| record.vector.clone())
        .collect::<Vec<_>>();
    let dataset = Dataset::try_new(vectors)
        .unwrap_or_else(|error| panic!("{name} dataset is invalid: {error}"));

    let flat = FlatIndex::try_new(dataset.clone(), Metric::Cosine)
        .unwrap_or_else(|error| panic!("{name} flat index failed: {error}"));
    let max_connections = dataset.len().saturating_sub(1).clamp(1, 4);
    let hnsw = HnswIndex::try_new(
        dataset,
        Metric::Cosine,
        HnswConfig {
            max_connections,
            ef_construction: 32,
            ef_search: 32,
            max_level: 4,
            seed: 42,
        },
    )
    .unwrap_or_else(|error| panic!("{name} HNSW index failed: {error}"));

    let k = 3.min(records.len());
    let flat_results = flat
        .search(&query_vector, k)
        .unwrap_or_else(|error| panic!("{name} flat search failed: {error}"));
    let hnsw_results = hnsw
        .search(&query_vector, k)
        .unwrap_or_else(|error| panic!("{name} HNSW search failed: {error}"));
    let recall = recall_at_k(&flat_results, &hnsw_results, k);

    println!("\n[{name}] query: {query_text}");
    println!("  expected: {expected}");
    println!("  flat: {}", describe(&flat_results, &records));
    println!("  hnsw: {}", describe(&hnsw_results, &records));
    println!("  HNSW recall@{k} vs Flat: {recall:.3}");

    assert_eq!(
        records[flat_results[0].row].label, expected,
        "{name} flat top-1 mismatch"
    );
    assert_eq!(
        records[hnsw_results[0].row].label, expected,
        "{name} HNSW top-1 mismatch"
    );
    assert!(
        (recall - 1.0).abs() < 1e-12,
        "{name} HNSW recall@{k} should be 1.0, got {recall}"
    );
}

fn main() {
    let directory = env::args()
        .nth(1)
        .unwrap_or_else(|| "target/embedding-demo".to_owned());
    let directory = Path::new(&directory);
    run_case("image", directory);
    run_case("code", directory);
    println!("\nAll image/code embedding nearest-neighbor searches succeeded.");
}
