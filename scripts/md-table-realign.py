"""Realign markdown table pipes to the aligned style markdownlint MD060 wants.

Display-width aware: East Asian Wide/Fullwidth characters (emoji, CJK) count
as 2 columns, zero-width characters (variation selectors) as 0 — char-count
padding breaks MD060 on emoji-bearing tables (the 2026-09-16 lesson).

Usage: python3 scripts/md-table-realign.py FILE [FILE ...]
Only lines that belong to a table are touched; everything else passes through
unchanged. Idempotent.

A table is a run of pipe lines that does not continue a paragraph and whose
second row is the delimiter row — the rule GitHub, markdownlint and dprint
share, so any other run of pipe lines is paragraph text and is left alone.
Cells are split on unescaped pipes: a pipe inside a code span splits too,
so escape it (`\\|`) to keep it in the cell.

The column widths and delimiter cells follow dprint's markdown plugin
(0.22.1), so a realigned table is left alone by the next `dprint fmt` run: a
column is as wide as its widest cell and never narrower than its delimiter
needs (`-` one column, `:-` and `-:` two, `:-:` three), and the delimiter is
rendered to that width instead of widening the column.
"""

import sys
import unicodedata
from pathlib import Path


def display_width(text: str) -> int:
    width = 0
    for char in text:
        if unicodedata.combining(char) or char == "\ufe0f":
            continue
        width += 2 if unicodedata.east_asian_width(char) in ("W", "F") else 1
    return width


def split_row(line: str) -> list[str] | None:
    """Cells of a pipe line (None when the line is not one)."""
    stripped = line.strip()
    if not (stripped.startswith("|") and stripped.endswith("|")):
        return None
    inner = stripped[1:-1]
    cells: list[str] = []
    start = 0
    escaped = False
    for index, char in enumerate(inner):
        if char == "|" and not escaped:
            cells.append(inner[start:index])
            start = index + 1
        escaped = char == "\\" and not escaped
    cells.append(inner[start:])
    return cells


def is_delimiter(cells: list[str]) -> bool:
    return all(set(cell.strip()) <= set("-: ") and cell.strip() for cell in cells)


def table_starts_at(lines: list[str], index: int) -> bool:
    """Whether a table's header row is `lines[index]`."""
    if index > 0 and lines[index - 1].strip():
        return False
    header = split_row(lines[index])
    if header is None or index + 1 >= len(lines):
        return False
    delimiter = split_row(lines[index + 1])
    return delimiter is not None and is_delimiter(delimiter)


def column_alignments(delimiter: list[str]) -> list[tuple[str, bool]]:
    """(alignment, leading colon) per column, read from the delimiter row.

    dprint pads a column without colons like a `:---` column (to the right);
    the colon only survives in the delimiter it was written in. A cell
    without a dash is not an alignment at all: dprint writes it back as is.
    """
    columns = []
    for cell in delimiter:
        text = cell.strip()
        leading, trailing = text.startswith(":"), text.endswith(":")
        if "-" not in text:
            columns.append(("verbatim", False))
        elif leading and trailing:
            columns.append(("center", False))
        elif trailing:
            columns.append(("right", False))
        else:
            columns.append(("left", leading))
    return columns


def minimum_width(alignment: str, leading_colon: bool) -> int:
    """Columns the delimiter cell of an aligned column needs at the least."""
    if alignment == "center":
        return 3
    return 2 if alignment == "right" or leading_colon else 1


def pad(text: str, width: int, alignment: str) -> str:
    gap = width - display_width(text)
    if alignment == "right":
        return " " * gap + text
    if alignment == "center":
        leading = gap // 2
        return " " * leading + text + " " * (gap - leading)
    return text + " " * gap


def delimiter_cell(text: str, width: int, alignment: str, leading_colon: bool) -> str:
    if alignment == "verbatim":
        return text
    if alignment == "center":
        return ":" + "-" * (width - 2) + ":"
    if alignment == "right":
        return "-" * (width - 1) + ":"
    dashes = "-" * (width - 1 if leading_colon else width)
    return (":" if leading_colon else "") + dashes


def column_widths(
    header: list[str], rows: list[list[str]], alignments: list[tuple[str, bool]]
) -> list[int]:
    """Widest cell per column over the header and data rows, within the delimiter's minimum."""
    widths = []
    for index, (alignment, leading_colon) in enumerate(alignments):
        widest = max(display_width(row[index].strip()) for row in [header, *rows])
        floor = (
            widest
            if alignment == "verbatim"
            else minimum_width(alignment, leading_colon)
        )
        widths.append(max(widest, floor))
    return widths


def render(
    cells: list[str],
    widths: list[int],
    alignments: list[tuple[str, bool]],
    is_delimiter_row: bool,
) -> str:
    if is_delimiter_row:
        padded = [
            delimiter_cell(cell, width, alignment, leading_colon)
            for cell, width, (alignment, leading_colon) in zip(
                cells, widths, alignments
            )
        ]
    else:
        padded = [
            pad(cell.strip(), width, alignment)
            for cell, width, (alignment, _) in zip(cells, widths, alignments)
        ]
    return "|" + "|".join(" " + cell + " " for cell in padded) + "|"


def realign_table(lines: list[str]) -> list[str]:
    """The realigned lines of one table (header, delimiter row, data rows)."""
    block = [split_row(line) or [""] for line in lines]
    ncols = max(len(cells) for cells in block)
    block = [cells + [""] * (ncols - len(cells)) for cells in block]
    alignments = column_alignments(block[1])
    widths = column_widths(block[0], block[2:], alignments)
    return [
        render(cells, widths, alignments, index == 1)
        for index, cells in enumerate(block)
    ]


def realign(text: str) -> str:
    lines = text.split("\n")
    out: list[str] = []
    i = 0
    in_fence = False
    while i < len(lines):
        line = lines[i]
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
        if in_fence or not table_starts_at(lines, i):
            out.append(line)
            i += 1
            continue
        start = i
        while i < len(lines) and split_row(lines[i]) is not None:
            i += 1
        out.extend(realign_table(lines[start:i]))
    return "\n".join(out)


def main() -> None:
    if len(sys.argv) < 2:
        print(
            "Usage: python3 scripts/md-table-realign.py FILE [FILE ...]",
            file=sys.stderr,
        )
        sys.exit(2)
    for name in sys.argv[1:]:
        path = Path(name)
        try:
            old = path.read_text()
        except OSError as error:
            print(f"skipped {path}: {error.strerror or error}", file=sys.stderr)
            continue
        new = realign(old)
        if new != old:
            path.write_text(new)
            print(f"realigned {path}")
        else:
            print(f"already aligned {path}")


if __name__ == "__main__":
    main()
