#!/usr/bin/env python3
"""Vectorize CIFAR-10 test images and code samples with open-source models.

The script writes TSV files consumed by the Rust `embedding_search` example:
  image_records.tsv / image_query.tsv
  code_records.tsv / code_query.tsv
"""

from __future__ import annotations

import argparse
import gc
from pathlib import Path

import numpy as np
from PIL import Image
from sentence_transformers import SentenceTransformer
from torchvision.datasets import CIFAR10

CIFAR10_CLASSES = [
    "airplane",
    "automobile",
    "bird",
    "cat",
    "deer",
    "dog",
    "frog",
    "horse",
    "ship",
    "truck",
]
CIFAR10_PROMPTS = {
    "airplane": "a photo of an airplane",
    "automobile": "a photo of an automobile",
    "bird": "a photo of a bird",
    "cat": "a photo of a cat",
    "deer": "a photo of a deer",
    "dog": "a photo of a dog",
    "frog": "a photo of a frog",
    "horse": "a photo of a horse",
    "ship": "a photo of a ship",
    "truck": "a photo of a truck",
}


def as_rgb(image: Image.Image) -> Image.Image:
    return image.convert("RGB") if image.mode != "RGB" else image


def format_vector(vector: np.ndarray) -> str:
    vector = np.asarray(vector, dtype=np.float32).reshape(-1)
    if vector.size == 0 or not np.all(np.isfinite(vector)):
        raise ValueError("embedding must be a non-empty finite vector")
    return " ".join(f"{float(value):.9g}" for value in vector)


def write_records(path: Path, labels: list[str], vectors: np.ndarray) -> None:
    if len(labels) != len(vectors):
        raise ValueError("labels and vectors length mismatch")
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        for label, vector in zip(labels, vectors, strict=True):
            handle.write(f"{label}\t{format_vector(vector)}\n")


def write_queries(
    path: Path, queries: list[tuple[str, str, np.ndarray]]
) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        for expected, query, vector in queries:
            handle.write(f"{expected}\t{query}\t{format_vector(vector)}\n")


def build_image_embeddings(
    model_name: str, dataset_dir: Path, limit: int
) -> tuple[list[str], np.ndarray, list[tuple[str, str, np.ndarray]]]:
    dataset_dir.mkdir(parents=True, exist_ok=True)
    dataset = CIFAR10(root=str(dataset_dir), train=False, download=True)
    total = len(dataset) if limit <= 0 else min(limit, len(dataset))

    labels: list[str] = []
    images: list[Image.Image] = []
    for index in range(total):
        image, target = dataset[index]
        labels.append(f"cifar10:{CIFAR10_CLASSES[target]}")
        images.append(as_rgb(image))

    model = SentenceTransformer(model_name)
    vectors = model.encode(
        images,
        batch_size=64,
        convert_to_numpy=True,
        normalize_embeddings=True,
    )
    query_texts = [CIFAR10_PROMPTS[name] for name in CIFAR10_CLASSES]
    query_vectors = model.encode(
        query_texts,
        batch_size=len(query_texts),
        convert_to_numpy=True,
        normalize_embeddings=True,
    )
    queries = [
        (f"cifar10:{name}", text, np.asarray(vector, dtype=np.float32))
        for name, text, vector in zip(
            CIFAR10_CLASSES, query_texts, query_vectors, strict=True
        )
    ]

    del model, dataset
    gc.collect()
    return labels, np.asarray(vectors, dtype=np.float32), queries


def build_code_embeddings(
    model_name: str,
) -> tuple[list[str], np.ndarray, list[tuple[str, str, np.ndarray]]]:
    snippets = [
        (
            "rust_max",
            "fn largest(values: &[i32]) -> Option<i32> {\n    values.iter().copied().max()\n}",
        ),
        (
            "rust_hashmap_count",
            "let mut counts = HashMap::new();\nfor word in words {\n    *counts.entry(word).or_insert(0) += 1;\n}",
        ),
        (
            "python_sort",
            "items = sorted(items, key=lambda item: item.score, reverse=True)",
        ),
        (
            "js_http_server",
            "const server = http.createServer((req, res) => { res.end('hello'); });",
        ),
        (
            "sql_recent_orders",
            "SELECT id, total FROM orders WHERE created_at >= CURRENT_DATE - INTERVAL '7 days' LIMIT 20",
        ),
    ]
    labels = [label for label, _ in snippets]
    texts = [text for _, text in snippets]
    model = SentenceTransformer(model_name)
    vectors = model.encode(
        texts,
        batch_size=5,
        convert_to_numpy=True,
        normalize_embeddings=True,
    )
    query = "find the maximum value in a vector of integers"
    instruction = f"Instruct: Given a search query, retrieve relevant code snippets\nQuery: {query}"
    query_vector = model.encode(
        [instruction], convert_to_numpy=True, normalize_embeddings=True
    )[0]
    del model
    gc.collect()
    queries = [("rust_max", query, np.asarray(query_vector, dtype=np.float32))]
    return labels, np.asarray(vectors, dtype=np.float32), queries


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", type=Path, default=Path("target/embedding-demo"))
    parser.add_argument("--dataset-dir", type=Path, default=Path("target/cifar10"))
    parser.add_argument("--image-limit", type=int, default=0)
    parser.add_argument("--image-model", default="sentence-transformers/clip-ViT-B-32")
    parser.add_argument("--code-model", default="Qwen/Qwen3-Embedding-0.6B")
    args = parser.parse_args()

    args.output_dir.mkdir(parents=True, exist_ok=True)

    labels, vectors, queries = build_image_embeddings(
        args.image_model, args.dataset_dir, args.image_limit
    )
    write_records(args.output_dir / "image_records.tsv", labels, vectors)
    write_queries(args.output_dir / "image_query.tsv", queries)
    print(
        f"image dataset: CIFAR-10 test; model: {args.image_model}; "
        f"records={len(labels)}; classes={len(CIFAR10_CLASSES)}; "
        f"queries={len(queries)}; dimension={vectors.shape[1]}"
    )

    labels, vectors, queries = build_code_embeddings(args.code_model)
    write_records(args.output_dir / "code_records.tsv", labels, vectors)
    write_queries(args.output_dir / "code_query.tsv", queries)
    print(
        f"code model: {args.code_model}; records={len(labels)}; "
        f"queries={len(queries)}; dimension={vectors.shape[1]}"
    )


if __name__ == "__main__":
    main()