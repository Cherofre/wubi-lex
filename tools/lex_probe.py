from __future__ import annotations

import argparse
import struct
from dataclasses import dataclass
from pathlib import Path


MAGIC = b"imscwubi"
TABLE_OFFSET = 0xA8


@dataclass(frozen=True)
class LexRecord:
    code: str
    word: str
    weight: int
    offset: int


def parse_lex(path: Path) -> list[LexRecord]:
    data = path.read_bytes()
    if data[: len(MAGIC)] != MAGIC:
        raise ValueError(f"{path} is not a Microsoft Wubi lex file")
    if len(data) < TABLE_OFFSET:
        raise ValueError(f"{path} is too small to contain a lex table")

    file_size = struct.unpack_from("<I", data, 20)[0]
    end = min(file_size, len(data))
    offset = TABLE_OFFSET
    records: list[LexRecord] = []
    while offset + 14 <= end:
        length, weight, code_length = struct.unpack_from("<HHH", data, offset)
        if length == 0:
            break
        if length < 16 or offset + length > end:
            raise ValueError(f"bad lex record at offset {offset}: length={length}")

        code_bytes = data[offset + 6 : offset + 14]
        code = code_bytes[: code_length * 2].decode("utf-16le", errors="replace")
        text_length = length - 16
        text_start = offset + 14
        word = data[text_start : text_start + text_length].decode("utf-16le", errors="replace")
        records.append(LexRecord(code=code, word=word, weight=weight, offset=offset))
        offset += length
    return records


def main() -> int:
    parser = argparse.ArgumentParser(description="Inspect Microsoft Wubi .lex records.")
    parser.add_argument("path", type=Path)
    parser.add_argument("--prefix", action="append", default=[])
    args = parser.parse_args()

    records = parse_lex(args.path)
    prefixes = tuple(args.prefix)
    for record in records:
        if prefixes and not record.code.startswith(prefixes):
            continue
        print(f"{record.code}\t{record.word}\t{record.weight}\t{record.offset}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
