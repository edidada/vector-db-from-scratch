#!/usr/bin/env python3
"""Vectorize small image and code samples with open-source models.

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
from skimage import data


def as_rgb(image: np.ndarray, size: int = 224) -> Image.Image:
    pil_image = Image.fromarray(image)
    if pil_image.mode != "RGB":
        pil_image = pil_image.convert("RGB")
    return pil_image.resize((size, size))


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


def write_query(path: Path, expected: str, query: str, vector: np.ndarray) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write(f"{expected}\t{query}\t{format_vector(vector)}\n")


def build_image_embeddings(model_name: str) -> tuple[list[str], np.ndarray, str, str, np.ndarray]:
    labels = ["astronaut", "cat", "coffee", "camera"]
    images = [
        as_rgb(data.astronaut()),
        as_rgb(data.chelsea()),
        as_rgb(data.coffee()),
        as_rgb(data.camera()),
    ]
    model = SentenceTransformer(model_name)
    vectors = model.encode(images, batch_size=4, convert_to_numpy=True, normalize_embeddings=True)
    query = "a photo of a cat"
    query_vector = model.encode([query], convert_to_numpy=True, normalize_embeddings=True)[0]
    del model
    gc.collect()
    return labels, np.asarray(vectors, dtype=np.float32), "cat", query, np.asarray(query_vector, dtype=np.float32)


def build_code_embeddings(model_name: str) -> tuple[list[str], np.ndarray, str, str, np.ndarray]:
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
    vectors = model.encode(texts, batch_size=5, convert_to_numpy=True, normalize_embeddings=True)
    query = "find the maximum value in a vector of integers"
    instruction = f"Instruct: Given a search query, retrieve relevant code snippets\nQuery: {query}"
    query_vector = model.encode([instruction], convert_to_numpy=True, normalize_embeddings=True)[0]
    del model
    gc.collect()
    return labels, np.asarray(vectors, dtype=np.float32), "rust_max", query, np.asarray(query_vector, dtype=np.float32)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", type=Path, default=Path("target/embedding-demo"))
    parser.add_argument("--image-model", default="sentence-transformers/clip-ViT-B-32")
    parser.add_argument("--code-model", default="Qwen/Qwen3-Embedding-0.6B")
    args = parser.parse_args()

    args.output_dir.mkdir(parents=True, exist_ok=True)

    labels, vectors, expected, query, query_vector = build_image_embeddings(args.image_model)
    write_records(args.output_dir / "image_records.tsv", labels, vectors)
    write_query(args.output_dir / "image_query.tsv", expected, query, query_vector)
    print(f"image model: {args.image_model}; records={len(labels)}; dimension={vectors.shape[1]}")

    labels, vectors, expected, query, query_vector = build_code_embeddings(args.code_model)
    write_records(args.output_dir / "code_records.tsv", labels, vectors)
    write_query(args.output_dir / "code_query.tsv", expected, query, query_vector)
    print(f"code model: {args.code_model}; records={len(labels)}; dimension={vectors.shape[1]}")


if __name__ == "__main__":
    main()
