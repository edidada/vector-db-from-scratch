use std::collections::HashSet;
use std::mem::size_of;

use crate::search::DeterministicRng;
use crate::{Dataset, Metric, Neighbor, Result, VectorError, VectorIndex};

#[derive(Debug, Clone, Copy)]
pub struct IvfPqConfig {
    pub partitions: usize,
    pub probes: usize,
    pub iterations: usize,
    pub subquantizers: usize,
    pub codebook_size: usize,
    pub rerank: usize,
    pub seed: u64,
}

impl Default for IvfPqConfig {
    fn default() -> Self {
        Self {
            partitions: 16,
            probes: 4,
            iterations: 12,
            subquantizers: 4,
            codebook_size: 16,
            rerank: 32,
            seed: 0x5eed,
        }
    }
}

#[derive(Debug, Clone)]
struct QuantizedRow {
    row: usize,
    codes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct IvfPqIndex {
    dataset: Dataset,
    config: IvfPqConfig,
    centroids: Vec<Vec<f32>>,
    codebooks: Vec<Vec<Vec<f32>>>,
    lists: Vec<Vec<QuantizedRow>>,
}

impl IvfPqIndex {
    pub fn try_new(dataset: Dataset, metric: Metric, config: IvfPqConfig) -> Result<Self> {
        if metric != Metric::Euclidean {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ only supports Metric::Euclidean",
            ));
        }
        if config.subquantizers == 0 || dataset.dimension() % config.subquantizers != 0 {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ subquantizers must evenly divide the vector dimension",
            ));
        }
        let rows = dataset.len();
        if config.iterations == 0
            || config.partitions == 0
            || config.partitions > rows
            || config.probes == 0
            || config.probes > config.partitions
            || config.subquantizers == 0
            || config.codebook_size < 2
            || config.codebook_size > 256.min(rows)
            || config.rerank == 0
        {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ requires 1 <= probes <= partitions <= rows, iterations > 0, subquantizers > 0, 2 <= codebook_size <= min(256, rows), and rerank > 0",
            ));
        }

        let centroids = train_coarse_centroids(&dataset, &config);
        let mut row_partitions = Vec::with_capacity(rows);
        let mut residuals = Vec::with_capacity(rows);
        for row in 0..rows {
            let partition = nearest_centroid_f64(dataset.vector(row), &centroids);
            row_partitions.push(partition);
            let mut residual = Vec::with_capacity(dataset.dimension());
            for (&value, &centroid) in dataset.vector(row).iter().zip(&centroids[partition]) {
                let component = (f64::from(value) - f64::from(centroid)) as f32;
                if !component.is_finite() {
                    return Err(VectorError::InvalidConfig(
                        "IVF-PQ training residuals must remain finite",
                    ));
                }
                residual.push(component);
            }
            residuals.push(residual);
        }

        let slice_dimension = dataset.dimension() / config.subquantizers;
        let mut codebooks = Vec::with_capacity(config.subquantizers);
        for subquantizer in 0..config.subquantizers {
            let start = subquantizer * slice_dimension;
            let end = start + slice_dimension;
            let slices = residuals
                .iter()
                .map(|residual| residual[start..end].to_vec())
                .collect::<Vec<_>>();
            let mut rng = DeterministicRng::new(
                config
                    .seed
                    .wrapping_add(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(subquantizer as u64 + 1)),
            );
            let mut offsets = (0..rows).collect::<Vec<_>>();
            for upper in (1..offsets.len()).rev() {
                let index = rng.index(upper + 1);
                offsets.swap(upper, index);
            }
            let mut codewords = offsets
                .into_iter()
                .take(config.codebook_size)
                .map(|row| slices[row].clone())
                .collect::<Vec<_>>();

            let mut assignments = vec![usize::MAX; rows];
            for _ in 0..config.iterations {
                let next_assignments = (0..rows)
                    .map(|row| nearest_slice(&slices[row], &codewords))
                    .collect::<Vec<_>>();
                if next_assignments == assignments {
                    break;
                }
                assignments = next_assignments;

                let mut sums = vec![vec![0.0_f64; slice_dimension]; config.codebook_size];
                let mut counts = vec![0_usize; config.codebook_size];
                for (row, &codeword) in assignments.iter().enumerate() {
                    counts[codeword] += 1;
                    for (sum, &value) in sums[codeword].iter_mut().zip(&slices[row]) {
                        *sum += f64::from(value);
                    }
                }
                for codeword_index in 0..config.codebook_size {
                    let count = counts[codeword_index];
                    if count > 0 {
                        for dimension_index in 0..slice_dimension {
                            codewords[codeword_index][dimension_index] =
                                (sums[codeword_index][dimension_index] / count as f64) as f32;
                        }
                    }
                }
            }
            codebooks.push(codewords);
        }

        let mut lists = vec![Vec::new(); config.partitions];
        for (row, residual) in residuals.iter().enumerate() {
            let mut codes = Vec::with_capacity(config.subquantizers);
            for (subquantizer, codebook) in codebooks.iter().enumerate() {
                let start = subquantizer * slice_dimension;
                let slice = &residual[start..start + slice_dimension];
                let codeword = nearest_slice(slice, codebook);
                codes.push(codeword as u8);
            }
            lists[row_partitions[row]].push(QuantizedRow { row, codes });
        }

        Ok(Self {
            dataset,
            config,
            centroids,
            codebooks,
            lists,
        })
    }

    pub fn centroids(&self) -> &[Vec<f32>] {
        &self.centroids
    }

    pub fn codebooks(&self) -> &[Vec<Vec<f32>>] {
        &self.codebooks
    }

    pub fn list_sizes(&self) -> Vec<usize> {
        self.lists.iter().map(Vec::len).collect()
    }

    pub fn encoded_bytes(&self) -> usize {
        self.lists.iter().flatten().map(|row| row.codes.len()).sum()
    }

    pub fn codebook_bytes(&self) -> usize {
        self.codebooks
            .iter()
            .flatten()
            .map(|centroid| centroid.len() * size_of::<f32>())
            .sum()
    }

    pub fn full_precision_bytes(&self) -> usize {
        self.dataset.len() * self.dataset.dimension() * size_of::<f32>()
    }

    pub fn search_with_probes(
        &self,
        query: &[f32],
        k: usize,
        probes: usize,
        rerank: usize,
    ) -> Result<Vec<Neighbor>> {
        self.dataset.validate_query(query, Metric::Euclidean)?;
        if probes == 0 || probes > self.config.partitions {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ probes must satisfy 1 <= probes <= partitions",
            ));
        }
        if rerank == 0 {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ rerank must be greater than zero",
            ));
        }

        let mut ranked_centroids = self
            .centroids
            .iter()
            .enumerate()
            .map(|(partition, centroid)| (squared_l2_f64(query, centroid), partition))
            .collect::<Vec<_>>();
        ranked_centroids.sort_by(|left, right| {
            left.0
                .total_cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
        });

        let slice_dimension = self.dataset.dimension() / self.config.subquantizers;
        let shortlist_budget = rerank.max(k).min(self.dataset.len());
        let mut scored = Vec::new();
        for &(_, partition) in ranked_centroids.iter().take(probes) {
            let residual_query = query
                .iter()
                .zip(&self.centroids[partition])
                .map(|(&query_value, &centroid)| f64::from(query_value) - f64::from(centroid))
                .collect::<Vec<_>>();
            let tables = self
                .codebooks
                .iter()
                .enumerate()
                .map(|(subquantizer, codebook)| {
                    let start = subquantizer * slice_dimension;
                    let query_slice = &residual_query[start..start + slice_dimension];
                    codebook
                        .iter()
                        .map(|codeword| {
                            query_slice
                                .iter()
                                .zip(codeword)
                                .map(|(&query_value, &codeword_value)| {
                                    let delta = query_value - f64::from(codeword_value);
                                    delta * delta
                                })
                                .sum::<f64>()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            for encoded in &self.lists[partition] {
                let score = encoded
                    .codes
                    .iter()
                    .enumerate()
                    .map(|(subquantizer, &code)| tables[subquantizer][code as usize])
                    .sum::<f64>();
                scored.push((score, encoded.row));
            }
        }
        scored.sort_by(|left, right| {
            left.0
                .total_cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
        });
        scored.truncate(shortlist_budget);
        let shortlist_len = scored.len();

        let mut valid = Vec::new();
        for (_, row) in scored {
            let exact = squared_l2_f64(query, self.dataset.vector(row)).sqrt();
            let distance = exact as f32;
            if exact.is_finite() && distance.is_finite() {
                valid.push(Neighbor { row, distance });
            }
        }
        if valid.len() < k.min(shortlist_len) {
            return Err(VectorError::InvalidConfig(
                "IVF-PQ result distances must remain representable as finite f32",
            ));
        }
        valid.sort_unstable();
        valid.truncate(k);
        Ok(valid)
    }
}

fn squared_l2_f64(left: &[f32], right: &[f32]) -> f64 {
    left.iter()
        .zip(right)
        .map(|(&left, &right)| {
            let delta = f64::from(left) - f64::from(right);
            delta * delta
        })
        .sum()
}

fn nearest_centroid_f64(vector: &[f32], centroids: &[Vec<f32>]) -> usize {
    let mut best = 0;
    let mut best_distance = squared_l2_f64(vector, &centroids[0]);
    for (partition, centroid) in centroids.iter().enumerate().skip(1) {
        let distance = squared_l2_f64(vector, centroid);
        if distance.total_cmp(&best_distance).is_lt() {
            best = partition;
            best_distance = distance;
        }
    }
    best
}

fn nearest_slice(slice: &[f32], codewords: &[Vec<f32>]) -> usize {
    let mut best = 0;
    let mut best_distance = squared_l2_f64(slice, &codewords[0]);
    for (codeword, candidate) in codewords.iter().enumerate().skip(1) {
        let distance = squared_l2_f64(slice, candidate);
        if distance.total_cmp(&best_distance).is_lt() {
            best = codeword;
            best_distance = distance;
        }
    }
    best
}

fn train_coarse_centroids(dataset: &Dataset, config: &IvfPqConfig) -> Vec<Vec<f32>> {
    let mut rng = DeterministicRng::new(config.seed);
    let mut offsets = (0..dataset.len()).collect::<Vec<_>>();
    for upper in (1..offsets.len()).rev() {
        let index = rng.index(upper + 1);
        offsets.swap(upper, index);
    }
    let mut centroids = offsets
        .into_iter()
        .take(config.partitions)
        .map(|row| dataset.vector(row).to_vec())
        .collect::<Vec<_>>();
    let mut assignments = vec![usize::MAX; dataset.len()];
    for _ in 0..config.iterations {
        let next_assignments = (0..dataset.len())
            .map(|row| nearest_centroid_f64(dataset.vector(row), &centroids))
            .collect::<Vec<_>>();
        if next_assignments == assignments {
            break;
        }
        assignments = next_assignments;

        let mut sums = vec![vec![0.0_f64; dataset.dimension()]; config.partitions];
        let mut counts = vec![0_usize; config.partitions];
        for (row, &partition) in assignments.iter().enumerate() {
            counts[partition] += 1;
            for (sum, &value) in sums[partition].iter_mut().zip(dataset.vector(row)) {
                *sum += f64::from(value);
            }
        }
        let mut empty_partitions = Vec::new();
        for partition in 0..config.partitions {
            if counts[partition] == 0 {
                empty_partitions.push(partition);
                continue;
            }
            centroids[partition] = sums[partition]
                .iter()
                .map(|sum| (*sum / counts[partition] as f64) as f32)
                .collect();
        }
        let mut reseeded_rows = HashSet::new();
        for partition in empty_partitions {
            let mut farthest: Option<(usize, f64)> = None;
            for row in 0..dataset.len() {
                if reseeded_rows.contains(&row) {
                    continue;
                }
                let nearest_distance = centroids
                    .iter()
                    .map(|centroid| squared_l2_f64(dataset.vector(row), centroid))
                    .fold(f64::INFINITY, f64::min);
                if farthest
                    .is_none_or(|(_, distance)| nearest_distance.total_cmp(&distance).is_gt())
                {
                    farthest = Some((row, nearest_distance));
                }
            }
            if let Some((row, _)) = farthest {
                centroids[partition] = dataset.vector(row).to_vec();
                reseeded_rows.insert(row);
            }
        }
    }
    centroids
}

impl VectorIndex for IvfPqIndex {
    fn kind(&self) -> &'static str {
        "ivf_pq"
    }

    fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    fn metric(&self) -> Metric {
        Metric::Euclidean
    }

    fn search(&self, query: &[f32], k: usize) -> Result<Vec<Neighbor>> {
        self.search_with_probes(query, k, self.config.probes, self.config.rerank)
    }
}
