#!/usr/bin/env python3
"""Writes the Markdown version of a page of the site from its <main> (ADR 0047), so that the words
are written once. For the tags the pages use, with the standard library only.

Usage: site-markdown.py <page.html> <address of the page>
"""
import re
import sys
from html.parser import HTMLParser
from urllib.parse import urljoin

VOID = {"img", "br", "meta", "link", "input", "path"}
MARKS = {"strong": "**", "em": "*", "i": "*", "code": "`", "kbd": "`"}
BLOCKS = {"p", "h1", "h2", "h3", "h4", "li", "dt", "dd", "caption", "figcaption", "tr", "summary"}


class Markdown(HTMLParser):
    def __init__(self, address: str) -> None:
        super().__init__()
        self.address, self.out, self.text = address, [], ""
        self.stack: list = []
        self.lists: list = []
        self.main = 0
        self.pre = False

    def skipped(self) -> bool:
        return not self.main or any(hidden for _, hidden, _ in self.stack)

    def flush(self, before: str = "", after: str = "") -> None:
        text = re.sub(r"\s+", " ", self.text).strip()
        self.text = ""
        if text:
            self.out.append(f"{before}{text}{after}")

    def handle_starttag(self, tag: str, pairs: list) -> None:
        values = dict(pairs)
        if tag == "main":
            self.main = 1
        # What only decorates, and the buttons, say nothing that the text does not.
        hidden = tag in ("script", "style", "button", "fieldset", "label", "math", "svg") or values.get("aria-hidden") == "true"
        # A drawing or a formula is told by its description.
        if tag in ("math", "svg") and values.get("aria-label") and not self.skipped():
            self.flush()
            self.text = f"[{'Formula' if tag == 'math' else 'Drawing'}: {values['aria-label']}]"
            self.flush()
        if tag not in VOID:
            self.stack.append((tag, hidden, values.get("href")))
        if self.skipped():
            return
        if tag == "pre":
            self.flush()
            self.pre = True
            return
        if self.pre:
            return
        if tag in BLOCKS or tag in ("ul", "ol", "table"):
            self.flush()
        if tag in ("ul", "ol"):
            self.lists.append(0 if tag == "ol" else None)
        elif tag == "table":
            self.rows = 0
        elif tag in ("td", "th") and self.text.strip():
            self.text += " | "
        elif tag == "td":
            self.text += "| "
        elif tag in MARKS:
            self.text += MARKS[tag]
        elif tag == "a":
            self.text += "["
        elif tag == "img" and values.get("alt"):
            self.text += f" ![{values['alt']}]({urljoin(self.address, values['src'].split('?')[0])}) "

    def handle_endtag(self, tag: str) -> None:
        if tag in VOID:
            return
        silent = self.skipped()
        _, _, href = self.stack.pop()
        if silent:
            return
        if tag == "pre":
            self.out.append(f"```\n{self.text.strip()}\n```")
            self.text, self.pre = "", False
        elif self.pre:
            return
        elif tag == "main":
            self.flush()
            self.main = 0
        elif tag in ("h1", "h2", "h3", "h4"):
            self.flush("#" * int(tag[1]) + " ")
        elif tag == "li" and self.lists:
            if self.lists[-1] is None:
                self.flush("- ")
            else:
                self.lists[-1] += 1
                self.flush(f"{self.lists[-1]}. ")
        elif tag in ("ul", "ol"):
            self.lists.pop()
        elif tag in ("dt", "caption", "summary"):
            self.flush("**", "**")
        elif tag == "tr":
            cells = self.text.strip().strip("|").split(" | ")
            self.text = " | ".join(cells)
            self.flush("| ", " |")
            if self.rows == 0:
                self.out[-1] += "\n|" + " --- |" * len(cells)
            self.rows += 1
        elif tag in BLOCKS:
            self.flush()
        elif tag in MARKS:
            self.text += MARKS[tag]
        elif tag == "a":
            # A link to a page leads to its Markdown.
            link = urljoin(self.address, href)
            self.text += f"]({link}{'.md' if '/flowers/' in link or link.endswith(('/statistics', '/app')) else ''})"

    def handle_data(self, data: str) -> None:
        if not self.skipped():
            self.text += data


def main() -> None:
    page = open(sys.argv[1], encoding="utf-8").read()
    reader = Markdown(sys.argv[2])
    reader.feed(page)
    text = ""
    for before, block in zip(["", *reader.out], reader.out):
        # The items of a list and the rows of a table stay together.
        joined = any(re.match(kind, before) and re.match(kind, block) for kind in (r"- ", r"\d+\. ", r"\| "))
        text += ("" if not text else "\n" if joined else "\n\n") + block
    print(f"{text}\n\nThis page: <{sys.argv[2]}>")


main()
