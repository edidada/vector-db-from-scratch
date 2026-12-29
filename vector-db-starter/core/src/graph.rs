use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

use crate::search::TopK;
use crate::{Dataset, Metric, Neighbor};

fn valid_row(row: usize, allowed_rows: usize, adjacency: &[Vec<usize>], dataset: &Dataset) -> bool {
    row < allowed_rows && row < adjacency.len() && row < dataset.len()
}

pub(crate) fn search_layer(
    dataset: &Dataset,
    metric: Metric,
    query: &[f32],
    adjacency: &[Vec<usize>],
    entry_points: &[usize],
    ef: usize,
    allowed_rows: usize,
) -> Vec<Neighbor> {
    let ef = ef.max(1);
    let mut visited = HashSet::new();
    let mut candidates = BinaryHeap::new();
    let mut results = TopK::new(ef);

    for &entry in entry_points {
        if !valid_row(entry, allowed_rows, adjacency, dataset) {
            continue;
        }
        if !visited.insert(entry) {
            continue;
        }
        let distance = metric.distance(dataset.vector(entry), query);
        if !distance.is_finite() {
            continue;
        }
        let neighbor = Neighbor {
            row: entry,
            distance,
        };
        candidates.push(Reverse(neighbor));
        results.push(neighbor);
    }

    while let Some(Reverse(current)) = candidates.pop() {
        let Some(worst) = results.worst() else {
            break;
        };
        if current > worst {
            break;
        }
        let Some(neighbors) = adjacency.get(current.row) else {
            continue;
        };
        for &row in neighbors {
            if !valid_row(row, allowed_rows, adjacency, dataset) || !visited.insert(row) {
                continue;
            }
            let distance = metric.distance(dataset.vector(row), query);
            if !distance.is_finite() {
                continue;
            }
            let neighbor = Neighbor { row, distance };
            if results.len() < ef || neighbor < results.worst().unwrap_or(neighbor) {
                candidates.push(Reverse(neighbor));
                results.push(neighbor);
            }
        }
    }
    results.into_sorted()
}

pub(crate) fn greedy_search(
    dataset: &Dataset,
    metric: Metric,
    query: &[f32],
    adjacency: &[Vec<usize>],
    entry: usize,
    allowed_rows: usize,
) -> usize {
    if !valid_row(entry, allowed_rows, adjacency, dataset) {
        return entry;
    }
    let mut current = Neighbor {
        row: entry,
        distance: metric.distance(dataset.vector(entry), query),
    };
    loop {
        let mut best = current;
        if let Some(neighbors) = adjacency.get(current.row) {
            for &row in neighbors {
                if !valid_row(row, allowed_rows, adjacency, dataset) {
                    continue;
                }
                let distance = metric.distance(dataset.vector(row), query);
                if !distance.is_finite() {
                    continue;
                }
                let candidate = Neighbor { row, distance };
                if candidate < best {
                    best = candidate;
                }
            }
        }
        if best < current {
            current = best;
        } else {
            return current.row;
        }
    }
}

pub(crate) fn prune_neighbors(
    dataset: &Dataset,
    metric: Metric,
    owner: usize,
    neighbors: &mut Vec<usize>,
    max_connections: usize,
) {
    let mut seen = HashSet::new();
    let mut scored = neighbors
        .iter()
        .copied()
        .filter(|&row| row != owner && row < dataset.len() && seen.insert(row))
        .map(|row| Neighbor {
            row,
            distance: metric.distance(dataset.vector(owner), dataset.vector(row)),
        })
        .collect::<Vec<_>>();
    scored.sort_unstable_by(|left, right| {
        left.distance
            .total_cmp(&right.distance)
            .then_with(|| left.row.cmp(&right.row))
    });
    scored.truncate(max_connections);
    *neighbors = scored.into_iter().map(|neighbor| neighbor.row).collect();
    neighbors.sort_unstable();
}
