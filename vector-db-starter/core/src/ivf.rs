use std::collections::HashSet;

use crate::search::{DeterministicRng, TopK};
use crate::{Dataset, Metric, Neighbor, Result, VectorError, VectorIndex};

#[derive(Debug, Clone, Copy)]
pub struct IvfFlatConfig {
    pub partitions: usize,
    pub probes: usize,
    pub iterations: usize,
    pub seed: u64,
}

impl Default for IvfFlatConfig {
    fn default() -> Self {
        Self {
            partitions: 16,
            probes: 4,
            iterations: 12,
            seed: 0x5eed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct IvfFlatIndex {
    dataset: Dataset,
    metric: Metric,
    config: IvfFlatConfig,
    centroids: Vec<Vec<f32>>,
    lists: Vec<Vec<usize>>,
}

impl IvfFlatIndex {
    pub fn try_new(dataset: Dataset, metric: Metric, config: IvfFlatConfig) -> Result<Self> {
        dataset.validate_for_metric(metric)?;
        if config.iterations == 0
            || config.partitions == 0
            || config.partitions > dataset.len()
            || config.probes == 0
            || config.probes > config.partitions
        {
            return Err(VectorError::InvalidConfig(
                "IVFFlat requires 1 <= probes <= partitions <= rows and iterations > 0",
            ));
        }

        let mut rng = DeterministicRng::new(config.seed);
        let mut row_offsets = (0..dataset.len()).collect::<Vec<_>>();
        for upper in (1..row_offsets.len()).rev() {
            let index = rng.index(upper + 1);
            row_offsets.swap(upper, index);
        }
        let mut centroids = row_offsets
            .into_iter()
            .take(config.partitions)
            .map(|row| dataset.vector(row).to_vec())
            .collect::<Vec<_>>();

        let dimension = dataset.dimension();
        let mut assignments = vec![usize::MAX; dataset.len()];
        for _ in 0..config.iterations {
            let next_assignments = (0..dataset.len())
                .map(|row| nearest_centroid(&dataset, metric, &centroids, row))
                .collect::<Vec<_>>();
            if next_assignments == assignments {
                break;
            }
            assignments = next_assignments;

            let mut sums = vec![vec![0.0_f64; dimension]; config.partitions];
            let mut counts = vec![0_usize; config.partitions];
            for (row, &partition) in assignments.iter().enumerate() {
                counts[partition] += 1;
                for (sum, value) in sums[partition].iter_mut().zip(dataset.vector(row).iter()) {
                    *sum += f64::from(*value);
                }
            }

            let mut empty_partitions = Vec::new();
            for partition in 0..config.partitions {
                if counts[partition] == 0 {
                    empty_partitions.push(partition);
                    continue;
                }
                let mean = sums[partition]
                    .iter()
                    .map(|sum| *sum / counts[partition] as f64)
                    .collect::<Vec<_>>();
                if metric == Metric::Cosine {
                    let norm = mean.iter().map(|value| value * value).sum::<f64>().sqrt();
                    if norm == 0.0 || !norm.is_finite() {
                        let row = assignments
                            .iter()
                            .position(|&assigned| assigned == partition)
                            .expect("a non-empty partition has an assigned row");
                        centroids[partition] = dataset.vector(row).to_vec();
                    } else {
                        centroids[partition] =
                            mean.iter().map(|value| (value / norm) as f32).collect();
                    }
                } else {
                    centroids[partition] = mean.iter().map(|value| *value as f32).collect();
                }
            }

            let mut reseeded_rows = HashSet::new();
            for partition in empty_partitions {
                let mut farthest: Option<(usize, f32)> = None;
                for row in 0..dataset.len() {
                    if reseeded_rows.contains(&row) {
                        continue;
                    }
                    let nearest_distance = centroids
                        .iter()
                        .map(|centroid| metric.distance(dataset.vector(row), centroid))
                        .fold(f32::INFINITY, f32::min);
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

        let mut lists = vec![Vec::new(); config.partitions];
        for row in 0..dataset.len() {
            let partition = nearest_centroid(&dataset, metric, &centroids, row);
            lists[partition].push(row);
        }
        Ok(Self {
            dataset,
            metric,
            config,
            centroids,
            lists,
        })
    }

    pub fn centroids(&self) -> &[Vec<f32>] {
        &self.centroids
    }

    pub fn list_sizes(&self) -> Vec<usize> {
        self.lists.iter().map(Vec::len).collect()
    }

    pub fn search_with_probes(
        &self,
        query: &[f32],
        k: usize,
        probes: usize,
    ) -> Result<Vec<Neighbor>> {
        self.dataset.validate_query(query, self.metric)?;
        if probes == 0 || probes > self.config.partitions {
            return Err(VectorError::InvalidConfig(
                "IVFFlat probes must satisfy 1 <= probes <= partitions",
            ));
        }
        let mut ranked_centroids = self
            .centroids
            .iter()
            .enumerate()
            .map(|(partition, centroid)| Neighbor {
                row: partition,
                distance: self.metric.distance(centroid, query),
            })
            .collect::<Vec<_>>();
        ranked_centroids.sort_unstable();

        let mut result = TopK::new(k.min(self.dataset.len()));
        for centroid in ranked_centroids.into_iter().take(probes) {
            for &row in &self.lists[centroid.row] {
                result.push(Neighbor {
                    row,
                    distance: self.metric.distance(self.dataset.vector(row), query),
                });
            }
        }
        Ok(result.into_sorted())
    }
}

fn nearest_centroid(
    dataset: &Dataset,
    metric: Metric,
    centroids: &[Vec<f32>],
    row: usize,
) -> usize {
    let mut best = 0;
    let mut best_distance = metric.distance(dataset.vector(row), &centroids[0]);
    for (partition, centroid) in centroids.iter().enumerate().skip(1) {
        let distance = metric.distance(dataset.vector(row), centroid);
        if distance.total_cmp(&best_distance).is_lt() {
            best = partition;
            best_distance = distance;
        }
    }
    best
}

impl VectorIndex for IvfFlatIndex {
    fn kind(&self) -> &'static str {
        "ivf_flat"
    }

    fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    fn metric(&self) -> Metric {
        self.metric
    }

    fn search(&self, query: &[f32], k: usize) -> Result<Vec<Neighbor>> {
        self.search_with_probes(query, k, self.config.probes)
    }
}
