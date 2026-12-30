#!/usr/bin/env python3
"""Vectorize COCO val2017 images and code samples with open-source models.

The script writes TSV files consumed by the Rust `embedding_search` example:
  image_records.tsv / image_query.tsv
  code_records.tsv / code_query.tsv
"""

from __future__ import annotations

import argparse
import gc
import json
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from sentence_transformers import SentenceTransformer

COCO_VAL_URL = "http://images.cocodataset.org/zips/val2017.zip"
COCO_ANN_URL = "http://images.cocodataset.org/annotations/annotations_trainval2017.zip"


def ensure_coco(dataset_dir: Path) -> tuple[Path, Path]:
    dataset_dir.mkdir(parents=True, exist_ok=True)
    images_dir = dataset_dir / "val2017"
    captions_path = dataset_dir / "annotations" / "captions_val2017.json"

    if not images_dir.exists() or not any(images_dir.glob("*.jpg")):
        val_zip = dataset_dir / "val2017.zip"
        if not val_zip.exists():
            print(f"downloading {COCO_VAL_URL}")
            urllib.request.urlretrieve(COCO_VAL_URL, val_zip)
        print("extracting COCO val2017 images")
        with zipfile.ZipFile(val_zip) as archive:
            archive.extractall(dataset_dir)
        val_zip.unlink(missing_ok=True)

    if not captions_path.exists():
        annotations_zip = dataset_dir / "annotations_trainval2017.zip"
        if not annotations_zip.exists():
            print(f"downloading {COCO_ANN_URL}")
            urllib.request.urlretrieve(COCO_ANN_URL, annotations_zip)
        print("extracting COCO val2017 captions")
        with zipfile.ZipFile(annotations_zip) as archive:
            archive.extract("annotations/captions_val2017.json", dataset_dir)
        annotations_zip.unlink(missing_ok=True)

    return images_dir, captions_path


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


def clean_text(text: str) -> str:
    return " ".join(text.replace("\t", " ").replace("\r", " ").replace("\n", " ").split())


def write_queries(
    path: Path, queries: list[tuple[str, str, np.ndarray]]
) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        for expected, query, vector in queries:
            handle.write(
                f"{clean_text(expected)}\t{clean_text(query)}\t{format_vector(vector)}\n"
            )


def build_image_embeddings(
    model_name: str,
    dataset_dir: Path,
    limit: int,
    query_limit: int,
) -> tuple[list[str], np.ndarray, list[tuple[str, str, np.ndarray]]]:
    images_dir, captions_path = ensure_coco(dataset_dir)
    with captions_path.open(encoding="utf-8") as handle:
        annotations = json.load(handle)

    entries = sorted(annotations["images"], key=lambda item: item["id"])
    if limit > 0 and limit < len(entries):
        step = max(1, len(entries) // limit)
        entries = entries[::step][:limit]

    captions_by_image: dict[int, list[str]] = {}
    for caption in annotations["annotations"]:
        captions_by_image.setdefault(caption["image_id"], []).append(caption["caption"])

    labels = [f"coco:{entry['id']}" for entry in entries]
    model = SentenceTransformer(model_name)

    all_vectors: list[np.ndarray] = []
    chunk_size = 64
    for start in range(0, len(entries), chunk_size):
        batch_entries = entries[start : start + chunk_size]
        batch_images: list[Image.Image] = []
        for entry in batch_entries:
            with Image.open(images_dir / entry["file_name"]) as image:
                batch_images.append(image.convert("RGB"))
        batch_vectors = model.encode(
            batch_images,
            batch_size=16,
            convert_to_numpy=True,
            normalize_embeddings=True,
        )
        all_vectors.append(np.asarray(batch_vectors, dtype=np.float32))
        processed = min(start + chunk_size, len(entries))
        if processed % 512 == 0 or processed == len(entries):
            print(f"embedded images {processed}/{len(entries)}")

    vectors = np.concatenate(all_vectors, axis=0)

    if query_limit <= 0 or query_limit >= len(entries):
        query_entries = entries
    else:
        step = max(1, len(entries) // query_limit)
        query_entries = entries[::step][:query_limit]

    query_texts = [captions_by_image[entry["id"]][0] for entry in query_entries]
    query_vectors = model.encode(
        query_texts,
        batch_size=64,
        convert_to_numpy=True,
        normalize_embeddings=True,
    )
    queries = [
        (f"coco:{entry['id']}", text, np.asarray(vector, dtype=np.float32))
        for entry, text, vector in zip(
            query_entries, query_texts, query_vectors, strict=True
        )
    ]

    del model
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
    parser.add_argument("--dataset-dir", type=Path, default=Path("target/coco"))
    parser.add_argument("--image-limit", type=int, default=0)
    parser.add_argument("--query-limit", type=int, default=500)
    parser.add_argument("--image-model", default="sentence-transformers/clip-ViT-B-32")
    parser.add_argument("--code-model", default="Qwen/Qwen3-Embedding-0.6B")
    args = parser.parse_args()

    args.output_dir.mkdir(parents=True, exist_ok=True)

    labels, vectors, queries = build_image_embeddings(
        args.image_model, args.dataset_dir, args.image_limit, args.query_limit
    )
    write_records(args.output_dir / "image_records.tsv", labels, vectors)
    write_queries(args.output_dir / "image_query.tsv", queries)
    print(
        f"image dataset: COCO val2017; model: {args.image_model}; "
        f"records={len(labels)}; queries={len(queries)}; "
        f"dimension={vectors.shape[1]}"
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