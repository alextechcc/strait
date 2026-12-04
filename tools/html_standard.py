#!/usr/bin/env python3
"""Extracts HTML's attribute and event tables from the WHATWG standard's index
(https://html.spec.whatwg.org/multipage/indices.html), as the snapshot `html.graph`'s table
of attributes is generated from (`crates/graph-html/standard/`, OPEN_QUESTIONS 133).

    curl -o indices.html https://html.spec.whatwg.org/multipage/indices.html
    tools/html_standard.py indices.html crates/graph-html/standard
    cargo graph html-attributes          # writes crates/graph-html/attributes.graph

It reads two tables of the index and writes them as they are, one row a line, tab separated:

- `attributes.tsv`: "List of attributes (excluding event handler content attributes)": the
  attribute's name, its elements (`HTML elements` for every element) and its value, as the
  standard words them. What a value's words mean (a `Bool`, keywords, a text) is the
  generator's (`crates/cargo-graph/src/html_table.rs`), so that it is checked by its test.
- `events.tsv`: "List of event handler content attributes": the event's name (the attribute's
  without `on`) and its elements.

Each file starts with comment lines (`#`) naming the source and the day it was read.
"""
import datetime, html.parser, os, sys

class Tables(html.parser.HTMLParser):
    """The tables of a page, each its caption and its rows of cells' texts. The standard leaves
    out the end tags HTML allows it to (`</td>`, `</tr>`), so a cell or row ends where the next
    one starts too."""
    def __init__(self):
        super().__init__()
        self.tables, self.table, self.row, self.cell, self.in_caption = [], None, None, None, False

    def end_cell(self):
        if self.row is not None and self.cell is not None:
            self.row.append(" ".join(self.cell.split()))
        self.cell = None

    def end_row(self):
        self.end_cell()
        if self.row is not None and self.table is not None:
            self.table["rows"].append(self.row)
        self.row = None

    def handle_starttag(self, tag, attrs):
        if tag == "table":
            self.table = {"caption": "", "rows": []}
        elif self.table is None:
            return
        elif tag == "caption":
            self.in_caption = True
        elif tag == "tr":
            self.end_row()
            self.row = []
        elif tag in ("td", "th"):
            self.end_cell()
            self.cell = ""
        elif tag in ("thead", "tbody", "tfoot"):
            self.end_row()

    def handle_endtag(self, tag):
        if self.table is None:
            return
        if tag == "table":
            self.end_row()
            self.tables.append(self.table)
            self.table = None
        elif tag == "caption":
            self.in_caption = False
        elif tag == "tr":
            self.end_row()
        elif tag in ("td", "th"):
            self.end_cell()

    def handle_data(self, data):
        if self.table is None:
            return
        if self.in_caption:
            self.table["caption"] += data
        elif self.cell is not None:
            self.cell += data

def table(tables, starts):
    for t in tables:
        if " ".join(t["caption"].split()).startswith(starts):
            return t["rows"][1:]  # the first row is the heading
    sys.exit(f"no table whose caption starts {starts!r}")

def main():
    if len(sys.argv) != 3:
        sys.exit("usage: tools/html_standard.py <indices.html> <folder>")
    page, folder = sys.argv[1], sys.argv[2]
    parser = Tables()
    with open(page, encoding="utf-8") as f:
        parser.feed(f.read())
    day = datetime.date.today().isoformat()
    head = (f"# From the WHATWG HTML standard's index, {{}} (read {day}):\n"
            "# https://html.spec.whatwg.org/multipage/indices.html\n"
            "# Written by tools/html_standard.py; html.graph's table is generated from it by\n"
            "# `cargo graph html-attributes`.\n")
    attributes = table(parser.tables, "List of attributes (excluding event handler")
    with open(os.path.join(folder, "attributes.tsv"), "w", encoding="utf-8") as out:
        out.write(head.format('"List of attributes"'))
        out.write("# attribute\telements\tvalue\n")
        for row in attributes:
            name, elements, _description, value = row[:4]
            out.write(f"{name}\t{elements}\t{value}\n")
    events = table(parser.tables, "List of event handler content attributes")
    with open(os.path.join(folder, "events.tsv"), "w", encoding="utf-8") as out:
        out.write(head.format('"List of event handler content attributes"'))
        out.write("# event\telements\n")
        for row in events:
            name, elements = row[0], row[1]
            out.write(f"{name.removeprefix('on')}\t{elements}\n")

main()
