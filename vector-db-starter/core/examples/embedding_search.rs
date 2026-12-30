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

#[derive(Debug)]
struct Query {
    expected: String,
    text: String,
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

fn load_queries(path: &Path) -> Vec<Query> {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    let queries = content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            let expected = parts
                .next()
                .unwrap_or_else(|| panic!("missing expected label in {}", path.display()))
                .trim()
                .to_owned();
            let text = parts
                .next()
                .unwrap_or_else(|| panic!("missing query text in {}", path.display()))
                .trim()
                .to_owned();
            let vector = parse_vector(
                parts
                    .next()
                    .unwrap_or_else(|| panic!("missing query vector in {}", path.display())),
            );
            Query {
                expected,
                text,
                vector,
            }
        })
        .collect::<Vec<_>>();
    assert!(!queries.is_empty(), "{} has no queries", path.display());
    queries
}

fn top1_label<'a>(results: &[Neighbor], records: &'a [Record]) -> &'a str {
    &records[results[0].row].label
}

fn contains_expected(results: &[Neighbor], records: &[Record], expected: &str, k: usize) -> bool {
    results
        .iter()
        .take(k)
        .any(|neighbor| records[neighbor.row].label.as_str() == expected)
}

fn run_case(name: &str, directory: &Path, min_top1_accuracy: f64, min_top5_accuracy: f64) {
    let records = load_records(&directory.join(format!("{name}_records.tsv")));
    let queries = load_queries(&directory.join(format!("{name}_query.tsv")));
    let vectors = records
        .iter()
        .map(|record| record.vector.clone())
        .collect::<Vec<_>>();
    let dataset = Dataset::try_new(vectors)
        .unwrap_or_else(|error| panic!("{name} dataset is invalid: {error}"));

    let flat = FlatIndex::try_new(dataset.clone(), Metric::Cosine)
        .unwrap_or_else(|error| panic!("{name} flat index failed: {error}"));
    let max_connections = dataset.len().saturating_sub(1).clamp(1, 16);
    let hnsw = HnswIndex::try_new(
        dataset,
        Metric::Cosine,
        HnswConfig {
            max_connections,
            ef_construction: 64,
            ef_search: 128,
            max_level: 6,
            seed: 42,
        },
    )
    .unwrap_or_else(|error| panic!("{name} HNSW index failed: {error}"));

    let k = 10.min(records.len());
    let mut flat_top1_hits = 0usize;
    let mut flat_top5_hits = 0usize;
    let mut hnsw_top1_hits = 0usize;
    let mut hnsw_top5_hits = 0usize;
    let mut recall_sum = 0.0f64;

    println!(
        "\n[{name}] records={} queries={} k={k}",
        records.len(),
        queries.len()
    );
    for query in &queries {
        let flat_results = flat
            .search(&query.vector, k)
            .unwrap_or_else(|error| panic!("{name} flat search failed: {error}"));
        let hnsw_results = hnsw
            .search(&query.vector, k)
            .unwrap_or_else(|error| panic!("{name} HNSW search failed: {error}"));
        let recall = recall_at_k(&flat_results, &hnsw_results, k);
        recall_sum += recall;

        let flat_top1 = top1_label(&flat_results, &records);
        let hnsw_top1 = top1_label(&hnsw_results, &records);
        if flat_top1 == query.expected.as_str() {
            flat_top1_hits += 1;
        }
        if contains_expected(&flat_results, &records, &query.expected, 5.min(k)) {
            flat_top5_hits += 1;
        }
        if hnsw_top1 == query.expected.as_str() {
            hnsw_top1_hits += 1;
        }
        if contains_expected(&hnsw_results, &records, &query.expected, 5.min(k)) {
            hnsw_top5_hits += 1;
        }

        println!(
            "  query={:?} expected={} flat_top1={} (distance={:.4}) hnsw_top1={} recall@{k}={:.3}",
            query.text, query.expected, flat_top1, flat_results[0].distance, hnsw_top1, recall
        );
    }

    let query_count = queries.len() as f64;
    let flat_top1_accuracy = flat_top1_hits as f64 / query_count;
    let flat_top5_accuracy = flat_top5_hits as f64 / query_count;
    let hnsw_top1_accuracy = hnsw_top1_hits as f64 / query_count;
    let hnsw_top5_accuracy = hnsw_top5_hits as f64 / query_count;
    let mean_recall = recall_sum / query_count;

    println!(
        "  flat top1={flat_top1_accuracy:.3} top5={flat_top5_accuracy:.3}; \
         hnsw top1={hnsw_top1_accuracy:.3} top5={hnsw_top5_accuracy:.3}; \
         hnsw recall@{k} vs flat={mean_recall:.3}"
    );

    assert!(
        flat_top1_accuracy >= min_top1_accuracy,
        "{name} flat top1 accuracy {flat_top1_accuracy:.3} is below {min_top1_accuracy:.3}"
    );
    assert!(
        hnsw_top1_accuracy >= min_top1_accuracy,
        "{name} HNSW top1 accuracy {hnsw_top1_accuracy:.3} is below {min_top1_accuracy:.3}"
    );
    assert!(
        flat_top5_accuracy >= min_top5_accuracy,
        "{name} flat top5 accuracy {flat_top5_accuracy:.3} is below {min_top5_accuracy:.3}"
    );
    assert!(
        hnsw_top5_accuracy >= min_top5_accuracy,
        "{name} HNSW top5 accuracy {hnsw_top5_accuracy:.3} is below {min_top5_accuracy:.3}"
    );
    assert!(
        mean_recall >= 0.9,
        "{name} HNSW mean recall@{k} {mean_recall:.3} is below 0.9"
    );
}

fn main() {
    let directory = env::args()
        .nth(1)
        .unwrap_or_else(|| "target/embedding-demo".to_owned());
    let directory = Path::new(&directory);
    run_case("image", directory, 0.25, 0.5);
    run_case("code", directory, 1.0, 1.0);
    println!("\nAll image/code embedding nearest-neighbor searches succeeded.");
}
