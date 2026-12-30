#!/usr/bin/env python3
"""Verify image/code embeddings against a Qdrant service in GitHub Actions."""

from __future__ import annotations

import argparse
import time
from pathlib import Path

import numpy as np
from qdrant_client import QdrantClient
from qdrant_client.models import Distance, PointStruct, VectorParams


def parse_vector(raw: str) -> list[float]:
    values = [float(value) for value in raw.split()]
    if not values or not np.all(np.isfinite(values)):
        raise ValueError("embedding must be a non-empty finite vector")
    return values


def load_records(path: Path) -> tuple[list[str], np.ndarray]:
    labels: list[str] = []
    vectors: list[list[float]] = []
    with path.open(encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            label, raw_vector = line.split("\t", 1)
            labels.append(label.strip())
            vectors.append(parse_vector(raw_vector))
    if not labels:
        raise ValueError(f"{path} has no records")
    return labels, np.asarray(vectors, dtype=np.float32)


def load_queries(path: Path) -> list[tuple[str, str, np.ndarray]]:
    queries: list[tuple[str, str, np.ndarray]] = []
    with path.open(encoding="utf-8") as handle:
        for line in handle:
            line = line.rstrip("\r\n")
            if not line.strip():
                continue
            expected, text, raw_vector = line.split("\t", 2)
            queries.append(
                (
                    expected.strip(),
                    text.strip(),
                    np.asarray(parse_vector(raw_vector), dtype=np.float32),
                )
            )
    if not queries:
        raise ValueError(f"{path} has no queries")
    return queries


def wait_for_qdrant(client: QdrantClient, timeout_seconds: float = 120.0) -> None:
    deadline = time.monotonic() + timeout_seconds
    last_error: Exception | None = None
    while time.monotonic() < deadline:
        try:
            client.get_collections()
            return
        except Exception as error:  # noqa: BLE001
            last_error = error
            time.sleep(2)
    raise RuntimeError(f"Qdrant did not become ready in {timeout_seconds}s: {last_error}")


def recreate_collection(
    client: QdrantClient, name: str, labels: list[str], vectors: np.ndarray
) -> None:
    existing = {collection.name for collection in client.get_collections().collections}
    if name in existing:
        client.delete_collection(collection_name=name)
    client.create_collection(
        collection_name=name,
        vectors_config=VectorParams(
            size=vectors.shape[1],
            distance=Distance.COSINE,
        ),
    )
    points = [
        PointStruct(
            id=index + 1,
            vector=vector.tolist(),
            payload={"label": label},
        )
        for index, (label, vector) in enumerate(
            zip(labels, vectors, strict=True)
        )
    ]
    batch_size = 256
    for start in range(0, len(points), batch_size):
        client.upsert(
            collection_name=name,
            points=points[start : start + batch_size],
            wait=True,
        )


def search_points(
    client: QdrantClient, collection_name: str, vector: np.ndarray, limit: int
):
    if hasattr(client, "query_points"):
        response = client.query_points(
            collection_name=collection_name,
            query=vector.tolist(),
            limit=limit,
            with_payload=True,
        )
        return response.points
    return client.search(
        collection_name=collection_name,
        query_vector=vector.tolist(),
        limit=limit,
        with_payload=True,
    )


def run_case(
    client: QdrantClient,
    name: str,
    directory: Path,
    min_top1_accuracy: float,
    min_top5_accuracy: float,
) -> None:
    collection_name = f"embedding_demo_{name}"
    labels, vectors = load_records(directory / f"{name}_records.tsv")
    queries = load_queries(directory / f"{name}_query.tsv")
    recreate_collection(client, collection_name, labels, vectors)

    count = client.count(collection_name=collection_name, exact=True).count
    assert count == len(labels), f"{name} point count mismatch: {count} != {len(labels)}"

    k = min(10, len(labels))
    top1_hits = 0
    top5_hits = 0
    sample_query = queries[0]
    sample_results = None
    for expected, _, query_vector in queries:
        results = search_points(client, collection_name, query_vector, k)
        result_labels = [
            (point.payload or {}).get("label") for point in results
        ]
        if result_labels and result_labels[0] == expected:
            top1_hits += 1
        if expected in result_labels[:5]:
            top5_hits += 1
        if sample_results is None:
            sample_results = result_labels

    query_count = float(len(queries))
    top1_accuracy = top1_hits / query_count
    top5_accuracy = top5_hits / query_count
    print(
        f"[qdrant:{name}] records={len(labels)} queries={len(queries)} k={k} "
        f"top1={top1_accuracy:.3f} top5={top5_accuracy:.3f}"
    )
    print(
        f"  sample query={sample_query[1]!r} expected={sample_query[0]} "
        f"results={sample_results}"
    )
    assert top1_accuracy >= min_top1_accuracy, (
        f"{name} Qdrant top1 accuracy {top1_accuracy:.3f} "
        f"is below {min_top1_accuracy:.3f}"
    )
    assert top5_accuracy >= min_top5_accuracy, (
        f"{name} Qdrant top5 accuracy {top5_accuracy:.3f} "
        f"is below {min_top5_accuracy:.3f}"
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input-dir", type=Path, default=Path("target/embedding-demo"))
    parser.add_argument("--qdrant-url", default="http://localhost:6333")
    args = parser.parse_args()

    client = QdrantClient(url=args.qdrant_url)
    wait_for_qdrant(client)
    run_case(client, "image", args.input_dir, 0.25, 0.5)
    run_case(client, "code", args.input_dir, 1.0, 1.0)
    print("\nAll Qdrant embedding nearest-neighbor searches succeeded.")


if __name__ == "__main__":
    main()