use crate::graph::{greedy_search, prune_neighbors, search_layer};
use crate::search::DeterministicRng;
use crate::{Dataset, Metric, Neighbor, Result, VectorError, VectorIndex};

#[derive(Debug, Clone, Copy)]
pub struct HnswConfig {
    pub max_connections: usize,
    pub ef_construction: usize,
    pub ef_search: usize,
    pub max_level: usize,
    pub seed: u64,
}

impl Default for HnswConfig {
    fn default() -> Self {
        Self {
            max_connections: 12,
            ef_construction: 64,
            ef_search: 40,
            max_level: 16,
            seed: 0x5eed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HnswIndex {
    dataset: Dataset,
    metric: Metric,
    config: HnswConfig,
    levels: Vec<usize>,
    layers: Vec<Vec<Vec<usize>>>,
    entry_point: usize,
    top_level: usize,
}

impl HnswIndex {
    pub fn try_new(dataset: Dataset, metric: Metric, config: HnswConfig) -> Result<Self> {
        dataset.validate_for_metric(metric)?;
        if config.max_connections == 0
            || config.ef_construction < config.max_connections
            || config.ef_search == 0
            || config.max_level == 0
        {
            return Err(VectorError::InvalidConfig(
                "HNSW requires max_connections > 0, ef_construction >= max_connections, ef_search > 0, and max_level > 0",
            ));
        }

        let mut rng = DeterministicRng::new(config.seed);
        let mut levels = Vec::with_capacity(dataset.len());
        for _ in 0..dataset.len() {
            let mut level = 0;
            while level < config.max_level && rng.coin_flip() {
                level += 1;
            }
            levels.push(level);
        }

        let mut layers: Vec<Vec<Vec<usize>>> = Vec::new();
        let mut entry_point = 0;
        let mut top_level = 0;

        for row in 0..dataset.len() {
            let level = levels[row];
            while layers.len() <= level {
                layers.push(vec![Vec::new(); dataset.len()]);
            }
            if row == 0 {
                top_level = level;
                continue;
            }

            let mut entry = entry_point;
            if level < top_level {
                for layer_index in ((level + 1)..=top_level).rev() {
                    entry = greedy_search(
                        &dataset,
                        metric,
                        dataset.vector(row),
                        &layers[layer_index],
                        entry,
                        row,
                    );
                }
            }

            for layer_index in (0..=level.min(top_level)).rev() {
                let candidates = search_layer(
                    &dataset,
                    metric,
                    dataset.vector(row),
                    &layers[layer_index],
                    &[entry],
                    config.ef_construction,
                    row,
                );
                let selected = candidates
                    .iter()
                    .take(config.max_connections)
                    .map(|neighbor| neighbor.row)
                    .collect::<Vec<_>>();
                for &neighbor in &selected {
                    layers[layer_index][row].push(neighbor);
                    layers[layer_index][neighbor].push(row);
                }
                for &neighbor in &selected {
                    prune_neighbors(
                        &dataset,
                        metric,
                        neighbor,
                        &mut layers[layer_index][neighbor],
                        config.max_connections,
                    );
                    if !layers[layer_index][neighbor].contains(&row) {
                        layers[layer_index][row].retain(|&candidate| candidate != neighbor);
                    }
                }
                prune_neighbors(
                    &dataset,
                    metric,
                    row,
                    &mut layers[layer_index][row],
                    config.max_connections,
                );
                if let Some(nearest) = candidates.first() {
                    entry = nearest.row;
                }
            }

            if level > top_level {
                entry_point = row;
                top_level = level;
            }
        }

        Ok(Self {
            dataset,
            metric,
            config,
            levels,
            layers,
            entry_point,
            top_level,
        })
    }

    pub fn levels(&self) -> &[usize] {
        &self.levels
    }

    pub fn top_level(&self) -> usize {
        self.top_level
    }

    pub fn search_with_ef(
        &self,
        query: &[f32],
        k: usize,
        ef_search: usize,
    ) -> Result<Vec<Neighbor>> {
        self.dataset.validate_query(query, self.metric)?;
        if ef_search == 0 {
            return Err(VectorError::InvalidConfig(
                "HNSW ef_search must be greater than zero",
            ));
        }
        let mut entry = self.entry_point;
        if self.top_level > 0 {
            for level in (1..=self.top_level).rev() {
                entry = greedy_search(
                    &self.dataset,
                    self.metric,
                    query,
                    &self.layers[level],
                    entry,
                    self.dataset.len(),
                );
            }
        }
        let width = ef_search.max(k);
        let mut neighbors = search_layer(
            &self.dataset,
            self.metric,
            query,
            &self.layers[0],
            &[entry],
            width,
            self.dataset.len(),
        );
        neighbors.truncate(k);
        Ok(neighbors)
    }

    pub fn layer(&self, level: usize) -> Option<&[Vec<usize>]> {
        self.layers.get(level).map(Vec::as_slice)
    }
}

impl VectorIndex for HnswIndex {
    fn kind(&self) -> &'static str {
        "hnsw"
    }

    fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    fn metric(&self) -> Metric {
        self.metric
    }

    fn search(&self, query: &[f32], k: usize) -> Result<Vec<Neighbor>> {
        self.search_with_ef(query, k, self.config.ef_search)
    }
}
