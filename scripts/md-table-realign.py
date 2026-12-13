"""Realign markdown table pipes to the aligned style markdownlint MD060 wants.

Display-width aware: East Asian Wide/Fullwidth characters (emoji, CJK) count
as 2 columns, zero-width characters (variation selectors) as 0 — char-count
padding breaks MD060 on emoji-bearing tables (the 2026-09-16 lesson).

Usage: python3 scripts/md-table-realign.py FILE [FILE ...]
Only lines that belong to a table (start with `|`) outside fenced code blocks
are touched; everything else passes through unchanged. Idempotent.

The column widths and separator cells follow dprint's markdown plugin
(0.22.1), so a realigned table is left alone by the next `dprint fmt` run: a
column is as wide as its widest cell, the separator is rendered to that width
(it never widens the column), and a `:---:` column keeps at least three
columns so its separator stays `:-:`.
"""

import re
import sys
import unicodedata
from pathlib import Path

BACKTICK_RUN = re.compile(r"`+")
CENTER_MINIMUM_WIDTH = 3


def display_width(text: str) -> int:
    width = 0
    for char in text:
        if unicodedata.combining(char) or char == "\ufe0f":
            continue
        width += 2 if unicodedata.east_asian_width(char) in ("W", "F") else 1
    return width


def code_span_end(inner: str, opening: int) -> int:
    """Offset past the code span that opens at `opening`.

    A span opens with a backtick run and closes with the next run of the
    same length; a pipe inside it is text. A span never crosses a cell
    border: when the closing run sits behind the next pipe, the opening run
    is plain text and that pipe still splits the row (dprint agrees).
    """
    run = len(BACKTICK_RUN.match(inner, opening).group())
    following = BACKTICK_RUN.search(inner, opening + run)
    if (
        following is not None
        and len(following.group()) == run
        and "|" not in inner[opening + run : following.start()]
    ):
        return following.end() - opening
    return run


def split_row(line: str) -> list[str] | None:
    stripped = line.strip()
    if not (stripped.startswith("|") and stripped.endswith("|")):
        return None
    inner = stripped[1:-1]
    cells: list[str] = []
    start = 0
    index = 0
    while index < len(inner):
        if inner[index] == "`":
            index += code_span_end(inner, index)
        elif inner[index] == "|":
            cells.append(inner[start:index])
            start = index + 1
            index += 1
        else:
            index += 1
    cells.append(inner[start:])
    return cells


def is_separator(cells: list[str]) -> bool:
    return all(set(c.strip()) <= set("-: ") and c.strip() for c in cells)


def column_alignments(separator: list[str]) -> list[tuple[str, bool]]:
    """(alignment, leading colon) per column, read from the separator row.

    dprint pads a column without colons like a `:---` column (to the right);
    the colon only survives in the separator it was written in. A cell
    without a dash is not an alignment at all: dprint writes it back as is.
    """
    columns = []
    for cell in separator:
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


def pad(text: str, width: int, alignment: str) -> str:
    gap = width - display_width(text)
    if alignment == "right":
        return " " * gap + text
    if alignment == "center":
        leading = gap // 2
        return " " * leading + text + " " * (gap - leading)
    return text + " " * gap


def separator_cell(text: str, width: int, alignment: str, leading_colon: bool) -> str:
    if alignment == "verbatim":
        return text
    if alignment == "center":
        return ":" + "-" * (width - 2) + ":"
    if alignment == "right":
        return "-" * (width - 1) + ":"
    dashes = "-" * (width - 1 if leading_colon else width)
    return (":" if leading_colon else "") + dashes


def column_widths(block: list[list[str]], alignments: list[tuple[str, bool]]) -> list[int]:
    """Widest cell per column over the non-separator rows only."""
    rows = [cells for cells in block if not is_separator(cells)]
    widths = []
    for index, (alignment, _) in enumerate(alignments):
        widest = max(display_width(cells[index].strip()) for cells in rows)
        widths.append(max(widest, CENTER_MINIMUM_WIDTH) if alignment == "center" else widest)
    return widths


def realign(text: str) -> str:
    lines = text.split("\n")
    out: list[str] = []
    i = 0
    in_fence = False
    while i < len(lines):
        line = lines[i]
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            out.append(line)
            i += 1
            continue
        if in_fence or split_row(line) is None:
            out.append(line)
            i += 1
            continue
        block: list[list[str]] = []
        start = i
        while i < len(lines):
            cells = split_row(lines[i])
            if cells is None:
                break
            block.append(cells)
            i += 1
        separator = next((c for c in block if is_separator(c)), None)
        if len(block) < 2 or separator is None:
            out.extend(lines[start:i])
            continue
        ncols = max(len(c) for c in block)
        block = [c + [""] * (ncols - len(c)) for c in block]
        alignments = column_alignments(separator + [""] * (ncols - len(separator)))
        widths = column_widths(block, alignments)
        for cells in block:
            if is_separator(cells):
                rendered = [
                    separator_cell(cell, width, alignment, leading_colon)
                    for cell, width, (alignment, leading_colon) in zip(cells, widths, alignments)
                ]
            else:
                rendered = [
                    pad(cell.strip(), width, alignment)
                    for cell, width, (alignment, _) in zip(cells, widths, alignments)
                ]
            out.append("|" + "|".join(" " + cell + " " for cell in rendered) + "|")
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
