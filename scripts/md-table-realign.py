"""Realign markdown table pipes to the aligned style markdownlint MD060 wants.

Display-width aware, the way dprint measures: East Asian Wide and Fullwidth
characters (emoji, CJK) count as 2 columns; control, format, combining and
enclosing marks (tabs, zero-width joiners, variation selectors) as 0; a soft
hyphen as 1. Char-count padding breaks MD060 on emoji-bearing tables (the
2026-09-16 lesson).

Usage:
    python3 scripts/md-table-realign.py FILE [FILE ...]
    python3 scripts/md-table-realign.py --self-test

Only lines that belong to a table are touched; everything else passes through
unchanged. Idempotent.

The rules are dprint's markdown plugin rules (0.22.1, the version BuildFlow
bundles), so a realigned table is left alone by the next `dprint fmt` run:

- A table opens where a line indented by fewer than four columns starts with
  a pipe, nothing above it continues a paragraph (blank line, heading, fence
  or thematic break), and the next line is its delimiter row: as many cells
  as the header, each made of dashes and colons and holding at least one
  dash.
- Every line up to the next blank line or block start (heading, fence,
  thematic break, quotation, list item, HTML) is a row of that table, pipes
  or not.
- Cells are split on unescaped pipes: a pipe inside a code span splits too,
  so escape it (`\\|`) to keep it in the cell. Outer pipes are optional.
- A column is as wide as its widest cell and never narrower than its
  delimiter needs, and the delimiter is rendered to that width instead of
  widening the column. A delimiter cell without a colon is the default; one
  with a colon but without a leading one is right-aligned; a single leading
  colon is left-aligned; two or more colons behind a leading one are
  centered.

Where the two tools part ways on purpose, the script keeps the text: a row
with more cells than the header is left as written (dprint drops the excess
cells) and reported on stderr. Shapes it hands to dprint because they are
malformed for markdownlint first: a table without a leading pipe, one inside
a quotation or a list, and one that directly follows a paragraph line. What
dprint does outside tables (blank lines around blocks, fence markers, the
newline at the end of a file) is not this script's job.

`--self-test` compares the script with golden tables captured from that
dprint plugin and exits non-zero on the first disagreement.
"""

import re
import sys
import unicodedata
from pathlib import Path

CODE_INDENT = 4
BLANK = " \t\n\r\v\f"
LIST_MARKER = re.compile(r"(?:[-+*]|\d{1,9}[.)])(?:[ \t]|$)")
THEMATIC_BREAK = re.compile(r"([-*_])(?:[ \t]*\1){2,}[ \t]*$")
FENCE = re.compile(r"(`{3,}|~{3,})")
ATX_HEADING = re.compile(r"#{1,6}(?:[ \t]|$)")
HTML_BLOCK = re.compile(r"<[A-Za-z!/?]")


def char_width(char: str) -> int:
    """Columns one character occupies on a terminal, as dprint counts them."""
    if char == "\u00ad":
        return 1
    if unicodedata.category(char) in ("Cc", "Cf", "Mn", "Me"):
        return 0
    return 2 if unicodedata.east_asian_width(char) in ("W", "F") else 1


def display_width(text: str) -> int:
    return sum(map(char_width, text))


def indent_of(line: str) -> int:
    """Columns before the first character that is not a space or a tab."""
    width = 0
    for char in line:
        if char == " ":
            width += 1
        elif char == "\t":
            width += 4 - width % 4
        else:
            break
    return width


def escaped_at(text: str, index: int) -> bool:
    """Whether the character at `index` is preceded by an odd number of backslashes."""
    backslashes = 0
    while index - backslashes > 0 and text[index - backslashes - 1] == "\\":
        backslashes += 1
    return backslashes % 2 == 1


def cells_of(line: str) -> list[str]:
    """A row's cells: trailing whitespace and a trailing hard-line-break
    backslash go, the outer pipes are optional, inner unescaped pipes split."""
    text = line.strip(BLANK)
    if text.endswith("\\") and not escaped_at(text, len(text) - 1):
        text = text[:-1]
    text = text.removeprefix("|")
    if text.endswith("|") and not escaped_at(text, len(text) - 1):
        text = text[:-1]
    cells: list[str] = []
    start = 0
    escaped = False
    for index, char in enumerate(text):
        if char == "|" and not escaped:
            cells.append(text[start:index])
            start = index + 1
        escaped = char == "\\" and not escaped
    cells.append(text[start:])
    return cells


def is_delimiter(cells: list[str]) -> bool:
    return all(
        "-" in text and set(text) <= set("-: ")
        for text in (cell.strip(BLANK) for cell in cells)
    )


def column_alignments(delimiter: list[str]) -> list[tuple[str, bool]]:
    """(alignment, leading colon) per column, read from the delimiter row.

    dprint pads a column without colons like a `:---` column (to the right);
    the colon only survives in the delimiter it was written in. A colon
    anywhere in the cell counts, wherever it stands.
    """
    columns = []
    for cell in delimiter:
        text = cell.strip(BLANK)
        colons = text.count(":")
        if colons == 0:
            columns.append(("left", False))
        elif not text.startswith(":"):
            columns.append(("right", False))
        elif colons == 1:
            columns.append(("left", True))
        else:
            columns.append(("center", False))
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
        widest = max(display_width(row[index].strip(BLANK)) for row in [header, *rows])
        widths.append(max(widest, minimum_width(alignment, leading_colon)))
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
            pad(cell.strip(BLANK), width, alignment)
            for cell, width, (alignment, _) in zip(cells, widths, alignments)
        ]
    return "|" + "|".join(" " + cell + " " for cell in padded) + "|"


def realign_table(rows: list[list[str]]) -> list[str]:
    """The realigned lines of one table (header, delimiter row, data rows)."""
    columns = len(rows[0])
    block = [cells + [""] * (columns - len(cells)) for cells in rows]
    alignments = column_alignments(block[1])
    widths = column_widths(block[0], block[2:], alignments)
    return [
        render(cells, widths, alignments, index == 1)
        for index, cells in enumerate(block)
    ]


def fence_marker(line: str) -> tuple[str, int] | None:
    """The fence a line opens or closes: (fence character, marker length)."""
    stripped = line.strip(BLANK)
    match = FENCE.match(stripped)
    if not match:
        return None
    marker = match.group(1)
    if marker[0] == "`" and "`" in stripped[len(marker) :]:
        return None
    return marker[0], len(marker)


def ends_block_above(previous: str) -> bool:
    """Whether the line above a table can hold no paragraph to continue."""
    stripped = previous.strip(BLANK)
    if indent_of(previous) < CODE_INDENT:
        if ATX_HEADING.match(stripped) or THEMATIC_BREAK.fullmatch(stripped):
            return True
        marker = fence_marker(previous)
        if marker and not stripped[marker[1] :].strip(BLANK):
            return True
    return not stripped


def starts_block(stripped: str) -> bool:
    """Whether a line inside a table's run opens another block instead of a row."""
    return bool(
        ATX_HEADING.match(stripped)
        or stripped.startswith(">")
        or FENCE.match(stripped)
        or THEMATIC_BREAK.fullmatch(stripped)
        or LIST_MARKER.match(stripped)
        or HTML_BLOCK.match(stripped)
    )


def opens_table(lines: list[str], index: int) -> bool:
    """Whether a table's header row is `lines[index]`."""
    header_line = lines[index]
    if indent_of(header_line) >= CODE_INDENT:
        return False
    stripped = header_line.strip(BLANK)
    if not stripped.startswith("|") or stripped == "|":
        return False
    if index > 0 and not ends_block_above(lines[index - 1]):
        return False
    if index + 1 >= len(lines):
        return False
    header, delimiter = cells_of(header_line), cells_of(lines[index + 1])
    return len(delimiter) == len(header) and is_delimiter(delimiter)


def realign(text: str, warnings: list[str] | None = None) -> str:
    lines = text.split("\n")
    out: list[str] = []
    index = 0
    fence: tuple[str, int] | None = None
    while index < len(lines):
        line = lines[index]
        marker = None if indent_of(line) >= CODE_INDENT else fence_marker(line)
        if fence is not None:
            out.append(line)
            if (
                marker
                and marker[0] == fence[0]
                and marker[1] >= fence[1]
                and not line.strip(BLANK)[marker[1] :].strip(BLANK)
            ):
                fence = None
            index += 1
            continue
        if marker:
            fence = marker
            out.append(line)
            index += 1
            continue
        if not opens_table(lines, index):
            out.append(line)
            index += 1
            continue
        end = index + 2
        while end < len(lines):
            stripped = lines[end].strip(BLANK)
            if not stripped or stripped == "|" or starts_block(stripped):
                break
            end += 1
        rows = [cells_of(row) for row in lines[index:end]]
        if any(len(cells) > len(rows[0]) for cells in rows):
            if warnings is not None:
                warnings.append(
                    f"line {index + 1}: a row has more cells than the header; "
                    "the table is left as written"
                )
            out.extend(lines[index:end])
        else:
            out.extend(realign_table(rows))
        index = end
    return "\n".join(out)


# --- golden tables: expected output captured from dprint's markdown plugin 0.22.1 ---
# Cases whose name ends in "(kept)" are the deliberate divergences named in the
# module docstring: the expected text is the script's own, dprint rewrites them.
GOLDEN: list[tuple[str, str, str]] = [
    (
        "wide-content",
        "# Title\n\n| Name | Value |\n| --- | --- |\n| x | 1 |\n| a longer name | 42 |\n\nAfter.\n",
        "# Title\n\n| Name          | Value |\n| ------------- | ----- |\n| x             | 1     |\n| a longer name | 42    |\n\nAfter.\n",
    ),
    (
        "narrow-number-column",
        "| # | Task |\n| --- | --- |\n| 1 | one |\n| 10 | ten |\n",
        "| #  | Task |\n| -- | ---- |\n| 1  | one  |\n| 10 | ten  |\n",
    ),
    (
        "alignment-markers",
        "| Left | Right | Center | Plain |\n| :--- | ---: | :---: | --- |\n| a | b | c | d |\n| longer | 12 | x | 1234 |\n",
        "| Left   | Right | Center | Plain |\n| :----- | ----: | :----: | ----- |\n| a      |     b |   c    | d     |\n| longer |    12 |   x    | 1234  |\n",
    ),
    (
        "alignment-markers-narrow",
        "| c | r |\n| :---: | ---: |\n| x | y |\n",
        "|  c  |  r |\n| :-: | -: |\n|  x  |  y |\n",
    ),
    (
        "escaped-pipe",
        "| Flag | Meaning |\n| --- | --- |\n| `a\\|b` | literal pipe |\n",
        "| Flag   | Meaning      |\n| ------ | ------------ |\n| `a\\|b` | literal pipe |\n",
    ),
    (
        "escaped-trailing-pipe",
        "| Flag |\n| --- |\n| a \\| |\n",
        "| Flag |\n| ---- |\n| a \\| |\n",
    ),
    (
        "empty-cells",
        "| A | B | C |\n| --- | --- | --- |\n|  | x |  |\n| filled |  | yes |\n",
        "| A      | B | C   |\n| ------ | - | --- |\n|        | x |     |\n| filled |   | yes |\n",
    ),
    (
        "wide-characters",
        "| 記号 | Emoji |\n| --- | --- |\n| 日本語 | 🚀 |\n| ab | ok |\n",
        "| 記号   | Emoji |\n| ------ | ----- |\n| 日本語 | 🚀    |\n| ab     | ok    |\n",
    ),
    (
        "not-a-table",
        "| a | b |\n| c | d |\n\n| e | f |\n| g | h |\n",
        "| a | b |\n| c | d |\n\n| e | f |\n| g | h |\n",
    ),
    (
        "table-in-fence",
        "```text\n| a | b |\n| --- | --- |\n| 1 | 2 |\n```\n",
        "```text\n| a | b |\n| --- | --- |\n| 1 | 2 |\n```\n",
    ),
    (
        "already-aligned",
        "| Key | Value |\n| --- | ----- |\n| a   | 1     |\n| bb  | 22    |\n",
        "| Key | Value |\n| --- | ----- |\n| a   | 1     |\n| bb  | 22    |\n",
    ),
    (
        "colon-in-the-middle",
        "| a | b |\n| --- | -:- |\n| 1 | 22 |\n",
        "| a |  b |\n| - | -: |\n| 1 | 22 |\n",
    ),
    (
        "two-leading-colons",
        "| a | b |\n| --- | ::- |\n| 1 | 22 |\n",
        "| a |  b  |\n| - | :-: |\n| 1 | 22  |\n",
    ),
    (
        "delimiter-cell-without-dash",
        "| a | b |\n| --- | :: |\n| 1 | 22 |\n",
        "| a | b |\n| --- | :: |\n| 1 | 22 |\n",
    ),
    (
        "delimiter-cell-count-differs",
        "| a | b |\n| --- |\n| 1 | 2 |\n",
        "| a | b |\n| --- |\n| 1 | 2 |\n",
    ),
    (
        "row-with-fewer-cells",
        "| a | b |\n| --- | --- |\n| 1 |\n| 1 | 2 |\n",
        "| a | b |\n| - | - |\n| 1 |   |\n| 1 | 2 |\n",
    ),
    (
        "four-space-indent-is-code",
        "    | a | b |\n    | --- | --- |\n    | 1 | 2 |\n",
        "    | a | b |\n    | --- | --- |\n    | 1 | 2 |\n",
    ),
    (
        "two-space-indent-is-a-table",
        "  | a | b |\n  | --- | --- |\n  | 1 | 2 |\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "trailing-space-on-a-row",
        "| a | b |\n| --- | --- |\n| 1 | 2 | \n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "trailing-spaces-on-the-header",
        "| a | b |   \n| --- | --- |\n| 1 | 2 |\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "trailing-backslash-on-a-row",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\\\n| 3 | 4 |\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n| 3 | 4 |\n",
    ),
    (
        "outer-pipes-optional",
        "| a | b\n| --- | ---\n| 1 | 2\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "text-line-continues-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\ntext\n",
        "| a    | b |\n| ---- | - |\n| 1    | 2 |\n| text |   |\n",
    ),
    (
        "link-reference-line-continues-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n[ref]: /u\n",
        "| a         | b |\n| --------- | - |\n| 1         | 2 |\n| [ref]: /u |   |\n",
    ),
    (
        "heading-ends-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n# x\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n# x\n",
    ),
    (
        "list-item-ends-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n- a\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n- a\n",
    ),
    (
        "thematic-break-ends-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n---\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n---\n",
    ),
    (
        "html-line-ends-the-table",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n<div>x</div>\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n<div>x</div>\n",
    ),
    (
        "table-after-a-heading",
        "# H\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n",
        "# H\n\n| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "table-right-after-a-heading",
        "# H\n| a | b |\n| --- | --- |\n| 1 | 2 |\n",
        "# H\n| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "table-after-a-thematic-break",
        "---\n| a | b |\n| --- | --- |\n| 1 | 2 |\n",
        "---\n| a | b |\n| - | - |\n| 1 | 2 |\n",
    ),
    (
        "fence-closer-with-text-keeps-the-fence",
        "```text\n``` not the end\n| a   | b |\n| --- | - |\n| 1 | 2 |\n```\n\n| c | d |\n| --- | --- |\n| 3 | 4 |\n",
        "```text\n``` not the end\n| a   | b |\n| --- | - |\n| 1 | 2 |\n```\n\n| c | d |\n| - | - |\n| 3 | 4 |\n",
    ),
    (
        "two-tables",
        "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n| ccc | d |\n| --- | --- |\n| 3 | 444 |\n",
        "| a | b |\n| - | - |\n| 1 | 2 |\n\n| ccc | d   |\n| --- | --- |\n| 3   | 444 |\n",
    ),
    (
        "width-tab",
        "| Sample | Note |\n| --- | --- |\n| 1\t2 | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| 1\t2     | x    |\n",
    ),
    (
        "width-joined-by-zwj",
        "| Sample | Note |\n| --- | --- |\n| 👨\u200d👩\u200d👧 | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| 👨\u200d👩\u200d👧 | x    |\n",
    ),
    (
        "width-zero-width-space",
        "| Sample | Note |\n| --- | --- |\n| a\u200bb | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| a\u200bb     | x    |\n",
    ),
    (
        "width-soft-hyphen",
        "| Sample | Note |\n| --- | --- |\n| a\xadb | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| a\xadb    | x    |\n",
    ),
    (
        "width-keycap",
        "| Sample | Note |\n| --- | --- |\n| 1️⃣ | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| 1️⃣      | x    |\n",
    ),
    (
        "width-tag-emoji",
        "| Sample | Note |\n| --- | --- |\n| 🏴\U000e0067\U000e0062\U000e0065\U000e006e\U000e0067\U000e007f | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| 🏴\U000e0067\U000e0062\U000e0065\U000e006e\U000e0067\U000e007f     | x    |\n",
    ),
    (
        "ideographic-space-is-cell-content",
        "| Sample | Note |\n| --- | --- |\n| \u3000x | n |\n",
        "| Sample | Note |\n| ------ | ---- |\n| \u3000x    | n    |\n",
    ),
    (
        "no-break-space-is-cell-content",
        "| S | N |\n| --- | --- |\n| \xa0x | n |\n",
        "| S  | N |\n| -- | - |\n| \xa0x | n |\n",
    ),
    (
        "vertical-tab-is-trimmed",
        "| S | N |\n| --- | --- |\n| \x0bx | n |\n",
        "| S | N |\n| - | - |\n| x | n |\n",
    ),
    (
        "space-before-the-pipe-is-not-a-row",
        "\xa0| S | N |\n\xa0| --- | --- |\n\xa0| ab | n |\n",
        "\xa0| S | N |\n\xa0| --- | --- |\n\xa0| ab | n |\n",
    ),
    (
        "space-after-the-pipe-is-not-a-row",
        "| S | N |\u3000\n| --- | --- |\u3000\n| ab | n |\u3000\n",
        "| S | N |\u3000\n| --- | --- |\u3000\n| ab | n |\u3000\n",
    ),
    (
        "width-combining-vowel-sign",
        "| Sample | Note |\n| --- | --- |\n| का | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| का     | x    |\n",
    ),
    (
        "width-spacing-mark",
        "| Sample | Note |\n| --- | --- |\n| कःकःकः | x |\n",
        "| Sample | Note |\n| ------ | ---- |\n| कःकःकः | x    |\n",
    ),
    (
        "tilde-fence (kept)",
        "~~~\n| a   | b |\n| --- | - |\n| 1 | 2 |\n~~~\n",
        "~~~\n| a   | b |\n| --- | - |\n| 1 | 2 |\n~~~\n",
    ),
    (
        "indented-fence (kept)",
        "  ```\n| a   | b |\n| --- | - |\n| 1 | 2 |\n  ```\n",
        "  ```\n| a   | b |\n| --- | - |\n| 1 | 2 |\n  ```\n",
    ),
    (
        "table-after-a-paragraph-line (kept)",
        "Text that runs on.\n| a   | b |\n| --- | - |\n| 1 | 2 |\n",
        "Text that runs on.\n| a   | b |\n| --- | - |\n| 1 | 2 |\n",
    ),
    (
        "table-without-a-leading-pipe (kept)",
        "a | b\n-- | --\n1 | 2\n",
        "a | b\n-- | --\n1 | 2\n",
    ),
    (
        "table-in-a-quotation (kept)",
        "> | a | b |\n> | --- | --- |\n> | 1 | 2 |\n",
        "> | a | b |\n> | --- | --- |\n> | 1 | 2 |\n",
    ),
    (
        "row-with-more-cells-than-the-header (kept)",
        "| a | b |\n| --- | --- |\n| 1 | 2 | 3 |\n| 1 | 2 |\n",
        "| a | b |\n| --- | --- |\n| 1 | 2 | 3 |\n| 1 | 2 |\n",
    ),
    (
        "tab-indented-table (kept)",
        "\t| a | b |\n\t| --- | --- |\n\t| 1 | 2 |\n",
        "\t| a | b |\n\t| --- | --- |\n\t| 1 | 2 |\n",
    ),
    (
        "no-newline-at-the-end (kept)",
        "| # | Task |\n| --- | --- |\n| 1 | one |\n| 10 | ten |",
        "| #  | Task |\n| -- | ---- |\n| 1  | one  |\n| 10 | ten  |",
    ),
]
# --- end of golden tables ---


def self_test() -> int:
    failures = 0
    for name, source, expected in GOLDEN:
        actual = realign(source)
        if actual != expected:
            failures += 1
            print(f"FAIL {name}")
            print(f"  expected: {expected!r}")
            print(f"  actual:   {actual!r}")
        elif realign(actual) != actual:
            failures += 1
            print(f"FAIL {name}: not idempotent")
    print(f"self-test: {len(GOLDEN) - failures} of {len(GOLDEN)} golden tables pass")
    return 1 if failures else 0


def main() -> None:
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    if len(sys.argv) < 2:
        print(
            "Usage: python3 scripts/md-table-realign.py FILE [FILE ...] | --self-test",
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
        warnings: list[str] = []
        new = realign(old, warnings)
        if new != old:
            path.write_text(new)
            print(f"realigned {path}")
        else:
            print(f"already aligned {path}")
        for warning in warnings:
            print(f"{path}: {warning}", file=sys.stderr)


if __name__ == "__main__":
    main()
