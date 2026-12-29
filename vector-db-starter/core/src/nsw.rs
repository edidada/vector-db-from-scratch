use crate::graph::{prune_neighbors, search_layer};
use crate::{Dataset, Metric, Neighbor, Result, VectorError, VectorIndex};

#[derive(Debug, Clone, Copy)]
pub struct NswConfig {
    pub max_connections: usize,
    pub ef_construction: usize,
    pub ef_search: usize,
}

impl Default for NswConfig {
    fn default() -> Self {
        Self {
            max_connections: 12,
            ef_construction: 48,
            ef_search: 32,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NswIndex {
    dataset: Dataset,
    metric: Metric,
    config: NswConfig,
    adjacency: Vec<Vec<usize>>,
    entry_point: usize,
}

impl NswIndex {
    pub fn try_new(dataset: Dataset, metric: Metric, config: NswConfig) -> Result<Self> {
        dataset.validate_for_metric(metric)?;
        if config.max_connections == 0
            || config.ef_construction < config.max_connections
            || config.ef_search == 0
        {
            return Err(VectorError::InvalidConfig(
                "NSW requires max_connections > 0, ef_construction >= max_connections, and ef_search > 0",
            ));
        }

        let mut adjacency = vec![Vec::new(); dataset.len()];
        let mut entry_point = 0;
        for row in 1..dataset.len() {
            let candidates = search_layer(
                &dataset,
                metric,
                dataset.vector(row),
                &adjacency,
                &[entry_point],
                config.ef_construction,
                row,
            );
            let selected = candidates
                .into_iter()
                .take(config.max_connections)
                .map(|neighbor| neighbor.row)
                .collect::<Vec<_>>();
            for &neighbor in &selected {
                adjacency[row].push(neighbor);
                adjacency[neighbor].push(row);
            }
            for &neighbor in &selected {
                let previous = adjacency[neighbor].clone();
                prune_neighbors(
                    &dataset,
                    metric,
                    neighbor,
                    &mut adjacency[neighbor],
                    config.max_connections,
                );
                for &dropped in &previous {
                    if !adjacency[neighbor].contains(&dropped) {
                        adjacency[dropped].retain(|&candidate| candidate != neighbor);
                    }
                }
            }
            adjacency[row].sort_unstable();
            entry_point = row;
        }
        Ok(Self {
            dataset,
            metric,
            config,
            adjacency,
            entry_point,
        })
    }

    pub fn adjacency(&self) -> &[Vec<usize>] {
        &self.adjacency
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
                "NSW ef_search must be greater than zero",
            ));
        }
        let width = ef_search.max(k);
        let mut neighbors = search_layer(
            &self.dataset,
            self.metric,
            query,
            &self.adjacency,
            &[self.entry_point],
            width,
            self.dataset.len(),
        );
        neighbors.truncate(k);
        Ok(neighbors)
    }
}

impl VectorIndex for NswIndex {
    fn kind(&self) -> &'static str {
        "nsw"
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
