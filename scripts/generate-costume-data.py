#!/usr/bin/env python3
"""Generate LTSDK costume metadata from the OPPW4 RDB name/hash catalog.

This script intentionally uses heuristics: the RDB catalog knows asset names and
hashes, but not a formal character/costume schema. The generated JSON should be
reviewed and can be enriched by hand later if OPPW4-specific edge cases appear.
"""

from __future__ import annotations

import argparse
import json
import re
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

MODEL_EXTENSIONS = {"g1m", "mtl", "grp", "oid", "oidex", "ktid", "swg"}
MODEL_PREFIXES = ("MPLC", "MVAR", "MCHG", "MDLC", "MNPC", "MEVC", "MSUB", "Parts")
PREFIX_KINDS = {
    "MPLC": "base",
    "MVAR": "variant",
    "MCHG": "change",
    "MDLC": "dlc",
    "MNPC": "npc",
    "MEVC": "event",
    "MSUB": "submodel",
    "Parts": "part",
}
TEXTURE_USAGES = {
    "alb": "albedo",
    "nmh": "normal_height",
    "rfr": "reflection",
    "s4m": "mask_s4m",
    "thk": "thickness",
    "air": "alpha_iridescence",
}
STOP_TOKENS = {
    "pc", "npc", "new", "chg", "change", "external", "skin",
    "young", "red", "gear", "gear5", "frf", "egh",
}
TEXTURE_RE = re.compile(
    r"^MPR_Bound_Character_(?P<model>[A-Za-z0-9]+)_(?P<body>.+?)_kids(?P<usage>[A-Za-z0-9]+)\.g1t$",
    re.IGNORECASE,
)


@dataclass
class CatalogAsset:
    hash: str
    name: str
    stem: str
    extension: str


@dataclass
class CatalogTexture:
    hash: str
    name: str
    model_key: str
    part: str
    usage: str
    usage_code: str
    variant: str | None


@dataclass
class CostumeBundle:
    stem: str
    prefix: str
    kind: str
    slot: str
    display_name: str
    confidence: int
    assets: dict[str, list[dict[str, str]]] = field(default_factory=lambda: defaultdict(list))
    textures: list[dict[str, str | None]] = field(default_factory=list)
    matched_by: list[str] = field(default_factory=list)


def normalize_token(value: str) -> str:
    value = value.lower().replace("-", "_").replace("'", "")
    value = re.sub(r"[^a-z0-9_]+", "_", value)
    value = re.sub(r"_+", "_", value).strip("_")
    return value


def split_tokens(value: str) -> list[str]:
    return [token for token in normalize_token(value).split("_") if token]


def compact_model_key(value: str) -> str:
    return re.sub(r"[^a-z0-9]", "", value.lower())


def parse_texture(name: str, raw_hash: str) -> CatalogTexture | None:
    match = TEXTURE_RE.match(name)
    if not match:
        return None
    raw_body = normalize_token(match.group("body"))
    tokens = [token for token in raw_body.split("_") if token]
    variant: str | None = None
    if "blend" in tokens:
        tokens.remove("blend")
        variant = "blend"
    if tokens and tokens[-1] in {"d", "h", "l", "r"}:
        variant = tokens[-1] if variant is None else f"{variant}_{tokens[-1]}"
        tokens = tokens[:-1]
    part = "_".join(tokens) if tokens else raw_body
    usage_code = match.group("usage").lower()
    return CatalogTexture(
        hash=raw_hash.strip().lower(),
        name=name,
        model_key=compact_model_key(match.group("model")),
        part=part,
        usage=TEXTURE_USAGES.get(usage_code, usage_code),
        usage_code=usage_code,
        variant=variant,
    )


def parse_catalog(path: Path) -> tuple[list[CatalogAsset], list[CatalogTexture]]:
    assets: list[CatalogAsset] = []
    textures: list[CatalogTexture] = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if "," not in line:
            continue
        raw_hash, raw_name = line.split(",", 1)
        name = raw_name.strip()
        texture = parse_texture(name, raw_hash)
        if texture is not None:
            textures.append(texture)
            continue
        if "." not in name:
            continue
        stem, extension = name.rsplit(".", 1)
        extension = extension.lower()
        if extension not in MODEL_EXTENSIONS:
            continue
        if not stem.startswith(MODEL_PREFIXES):
            continue
        assets.append(CatalogAsset(raw_hash.strip().lower(), name, stem, extension))
    return assets, textures


def character_tokens(character: dict[str, Any]) -> set[str]:
    tokens: set[str] = set()
    for key in ("canonical", "display_name", "model_stem"):
        value = character.get(key)
        if value:
            tokens.update(split_tokens(str(value)))
    for alias in character.get("aliases") or []:
        tokens.update(split_tokens(str(alias)))
    stem = character.get("model_stem")
    if stem and "_" in stem:
        tokens.add(normalize_token(str(stem).split("_", 1)[1]))
    return {token for token in tokens if len(token) >= 3 and token not in STOP_TOKENS}


def asset_prefix(stem: str) -> str:
    match = re.match(r"^(MPLC|MVAR|MCHG|MDLC|MNPC|MEVC|MSUB|Parts)", stem)
    return match.group(1) if match else "unknown"


def asset_code(stem: str) -> int | None:
    match = re.match(r"^[A-Z]+(\d+)", stem)
    if not match:
        return None
    return int(match.group(1))


def asset_tokens(stem: str) -> list[str]:
    parts = re.split(r"[_\W]+", stem)
    tokens: list[str] = []
    for part in parts:
        if not part:
            continue
        stripped = re.sub(r"^(MPLC|MVAR|MCHG|MDLC|MNPC|MEVC|MSUB)(\d+)", "", part)
        if stripped:
            tokens.extend(split_tokens(stripped))
    return [token for token in tokens if token not in STOP_TOKENS]


def display_from_stem(stem: str) -> str:
    body = re.sub(r"^(MPLC|MVAR|MCHG|MDLC|MNPC|MEVC|MSUB)(\d+)_?", "", stem)
    body = body.replace("_", " ").strip()
    return body or stem


def slot_from_stem(stem: str, character: dict[str, Any]) -> str:
    model_stem = character.get("model_stem")
    if model_stem and stem == model_stem:
        return "default"
    char_tokens = character_tokens(character)
    pieces = asset_tokens(stem)
    suffix = [token for token in pieces if token not in char_tokens]
    if not suffix:
        prefix = asset_prefix(stem).lower()
        code = asset_code(stem)
        return f"{prefix}_{code:03d}" if code is not None else normalize_token(stem)
    return "_".join(suffix)


def match_score(stem: str, character: dict[str, Any]) -> tuple[int, list[str]]:
    model_stem = character.get("model_stem")
    if model_stem and stem == model_stem:
        return 100, ["model_stem"]

    prefix = asset_prefix(stem)
    code = asset_code(stem)
    model_id = character.get("model_id")
    tokens = set(asset_tokens(stem))
    char_tokens = character_tokens(character)
    matched = sorted(tokens & char_tokens)

    score = 0
    reasons: list[str] = []
    if matched:
        score += 60 + min(len(matched) * 5, 20)
        reasons.append("token:" + "+".join(matched[:4]))
    if prefix in {"MPLC", "MVAR", "MCHG"} and model_id is not None and code == model_id:
        score += 35
        reasons.append("model_id")
    if prefix == "MDLC" and matched:
        score += 10
        reasons.append("dlc_name")
    if prefix in {"MSUB", "Parts"} and not matched:
        score -= 20
    return score, reasons


def build_costumes(
    characters: list[dict[str, Any]],
    assets: list[CatalogAsset],
    textures: list[CatalogTexture],
) -> dict[str, list[CostumeBundle]]:
    grouped_assets: dict[str, list[CatalogAsset]] = defaultdict(list)
    for asset in assets:
        grouped_assets[asset.stem].append(asset)

    bundles_by_character: dict[str, list[CostumeBundle]] = defaultdict(list)
    bundles_by_model_key: dict[str, CostumeBundle] = {}
    for stem, stem_assets in grouped_assets.items():
        scored: list[tuple[int, list[str], dict[str, Any]]] = []
        for character in characters:
            score, reasons = match_score(stem, character)
            if score >= 60:
                scored.append((score, reasons, character))
        if not scored:
            continue
        scored.sort(key=lambda item: item[0], reverse=True)
        score, reasons, character = scored[0]
        prefix = asset_prefix(stem)
        bundle = CostumeBundle(
            stem=stem,
            prefix=prefix,
            kind=PREFIX_KINDS.get(prefix, "unknown"),
            slot=slot_from_stem(stem, character),
            display_name=display_from_stem(stem),
            confidence=score,
            matched_by=reasons,
        )
        for asset in sorted(stem_assets, key=lambda item: (item.extension, item.name, item.hash)):
            bundle.assets[asset.extension].append({"name": asset.name, "hash": asset.hash})
        bundles_by_character[character["canonical"]].append(bundle)
        bundles_by_model_key[compact_model_key(stem)] = bundle

    for texture in textures:
        bundle = bundles_by_model_key.get(texture.model_key)
        if bundle is None:
            continue
        bundle.textures.append(
            {
                "part": texture.part,
                "usage": texture.usage,
                "usage_code": texture.usage_code,
                "variant": texture.variant,
                "name": texture.name,
                "hash": texture.hash,
            }
        )

    for bundles in bundles_by_character.values():
        ensure_unique_slots(bundles)
        for bundle in bundles:
            bundle.textures.sort(key=lambda item: (str(item["part"]), str(item["usage"]), str(item["name"])))
        bundles.sort(key=lambda bundle: (bundle.kind != "base", bundle.slot, bundle.stem))
    return bundles_by_character


def ensure_unique_slots(bundles: list[CostumeBundle]) -> None:
    seen: dict[str, int] = {}
    for bundle in sorted(bundles, key=lambda item: (item.kind != "base", item.slot, item.stem)):
        count = seen.get(bundle.slot, 0)
        seen[bundle.slot] = count + 1
        if count == 0:
            continue
        prefix = bundle.prefix.lower()
        code = asset_code(bundle.stem)
        suffix = f"{prefix}_{code:03d}" if code is not None else normalize_token(bundle.stem)
        candidate = f"{bundle.slot}_{suffix}"
        while candidate in seen:
            candidate = f"{candidate}_{seen[candidate] + 1}"
        bundle.slot = candidate
        seen[candidate] = 1


def bundle_to_json(bundle: CostumeBundle) -> dict[str, Any]:
    output = {
        "id": bundle.slot,
        "display_name": bundle.display_name,
        "asset_stem": bundle.stem,
        "kind": bundle.kind,
        "confidence": bundle.confidence,
        "matched_by": bundle.matched_by,
        "assets": {key: value for key, value in sorted(bundle.assets.items())},
    }
    if bundle.textures:
        output["textures"] = bundle.textures
    return output


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate OPPW4 costume metadata")
    parser.add_argument("--characters", type=Path, default=Path("src/data/characters.generated.json"))
    parser.add_argument("--catalog", type=Path, default=Path("oppw4-data/name_hash_catalog.txt"))
    parser.add_argument("--output", type=Path, default=Path("oppw4-data/costumes.generated.json"))
    args = parser.parse_args()

    characters = json.loads(args.characters.read_text(encoding="utf-8"))
    assets, textures = parse_catalog(args.catalog)
    costumes = build_costumes(characters, assets, textures)
    output = []
    for character in characters:
        character_id = character["canonical"]
        bundles = costumes.get(character_id, [])
        if not bundles:
            continue
        output.append({
            "character_id": character_id,
            "costumes": [bundle_to_json(bundle) for bundle in bundles],
        })

    args.output.write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    texture_count = sum(
        len(costume.get("textures", []))
        for row in output
        for costume in row["costumes"]
    )
    print(
        f"wrote {args.output} ({sum(len(row['costumes']) for row in output)} costumes, "
        f"{texture_count} textures across {len(output)} characters)"
    )


if __name__ == "__main__":
    main()

