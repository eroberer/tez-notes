#!/usr/bin/env python3
"""Builds the website from site/ into docs/ (GitHub Pages). Standard library only.

    python3 scripts/build_site.py

site/index.html is the English page and the template; site/tr.json holds the
Turkish text for every data-i18n / data-i18n-alt / data-i18n-label key (plus
title and description). Writes, minified:
  docs/index.html, docs/tr/index.html, docs/sitemap.xml, docs/robots.txt
The version comes from the workspace Cargo.toml.
"""
import html
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = "https://eroberer.github.io/tez-notes/"
SHOT_WIDTHS = (960, 1600, 2720)
SHOT_SIZE = (2720, 1720)
ROW_SIZES = "(max-width: 860px) calc(100vw - 58px), 706px"
BLOCK = "html|head|body|main|div|section|header|footer|nav|ul|li|figure|figcaption|table|tbody|tr|td|p|h1|h2|h3|meta|link|title|style|script|picture|source|img|button|svg|path|circle|rect|text"


def version() -> str:
    m = re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "Cargo.toml").read_text(), re.M)
    return m.group(1)


def shot(m: re.Match, root: str) -> str:
    attrs = dict(re.findall(r'([\w-]+)(?:="([^"]*)")?', m.group(1)))
    name = attrs["name"]
    sizes = attrs.get("sizes") or ROW_SIZES
    srcset = lambda suffix: ", ".join(f"{root}screenshots/{name}{suffix}-{w}.webp {w}w" for w in SHOT_WIDTHS)
    load = 'fetchpriority="high"' if "eager" in attrs else 'loading="lazy"'
    w, h = SHOT_SIZE
    return (
        f'<picture><source data-dark media="(prefers-color-scheme: dark)" srcset="{srcset("-dark")}" sizes="{sizes}">'
        f'<img src="{root}screenshots/{name}-1600.webp" srcset="{srcset("")}" sizes="{sizes}" width="{w}" height="{h}" '
        f'{load} decoding="async" alt="{attrs["alt"]}"></picture>'
    )


def translate(page: str, tr: dict) -> str:
    def text(m):
        return f"{m.group(1)}{tr[m.group(3)]}</{m.group(2)}>"

    page = re.sub(r'(<(\w+)[^>]*? data-i18n="(\w+)"[^>]*>).*?</\2>', text, page, flags=re.S)
    page = re.sub(r'(data-i18n-alt="(\w+)"[^>]*? alt=")[^"]*', lambda m: m.group(1) + html.escape(tr[m.group(2)]), page)
    page = re.sub(r'(data-i18n-label="(\w+)"[^>]*? aria-label=")[^"]*', lambda m: m.group(1) + html.escape(tr[m.group(2)]), page)
    return page


def minify_css(css: str) -> str:
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    css = re.sub(r"\s+", " ", css)
    css = re.sub(r"\s*([{}:;,>])\s*", r"\1", css)
    return css.replace(";}", "}").strip()


def minify_js(js: str) -> str:
    js = re.sub(r"^\s*//.*$", "", js, flags=re.M)
    return "".join(line.strip() for line in js.splitlines())


def minify(page: str) -> str:
    page = re.sub(r"<!--.*?-->", "", page, flags=re.S)
    page = re.sub(r"<style>(.*?)</style>", lambda m: f"<style>{minify_css(m.group(1))}</style>", page, flags=re.S)
    page = re.sub(r"<script>(.*?)</script>", lambda m: f"<script>{minify_js(m.group(1))}</script>", page, flags=re.S)
    page = re.sub(r' data-i18n(?:-alt|-label)?="\w+"', "", page)
    page = re.sub(r"\s+", " ", page)
    page = re.sub(rf"\s*(</?(?:{BLOCK})\b[^>]*>)\s*", r"\1", page)
    return page.strip() + "\n"


def ld_json(lang: str, d: dict, ver: str) -> str:
    data = {
        "@context": "https://schema.org",
        "@type": "SoftwareApplication",
        "name": "Tez",
        "url": SITE if lang == "en" else SITE + "tr/",
        "description": d["description"],
        "applicationCategory": "ProductivityApplication",
        "operatingSystem": "Windows 10, Windows 11, macOS",
        "softwareVersion": ver,
        "downloadUrl": "https://github.com/eroberer/tez-notes/releases/latest",
        "license": "https://opensource.org/licenses/MIT",
        "image": SITE + "og.jpg",
        "screenshot": SITE + "screenshots/notes-1600.webp",
        "inLanguage": ["en", "tr"],
        "author": {"@type": "Person", "name": "Fatih Şimşek"},
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
    }
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"))


def build(lang: str, template: str, tr: dict, ver: str) -> str:
    root = "./" if lang == "en" else "../"
    page = template
    if lang == "tr":
        page = translate(page, tr)
    en = {
        "title": "Tez — notes and boards, without the wait",
        "description": "Tez is a small, native notes app with kanban boards. It opens instantly, works offline and keeps everything on your computer.",
    }
    d = tr if lang == "tr" else en
    values = {
        "lang": lang,
        "title": html.escape(d["title"]),
        "description": html.escape(d["description"]),
        "url": SITE if lang == "en" else SITE + "tr/",
        "site": SITE,
        "locale": "en_US" if lang == "en" else "tr_TR",
        "ld": ld_json(lang, d, ver),
        "en_current": ' aria-current="page"' if lang == "en" else "",
        "tr_current": ' aria-current="page"' if lang == "tr" else "",
        "version": ver,
        "R": root,
    }
    page = re.sub(r"<x-shot\b([^>]*)></x-shot>", lambda m: shot(m, root), page)
    page = re.sub(r"\{(\w+)\}", lambda m: values.get(m.group(1), m.group(0)), page)
    return minify(page)


def main() -> None:
    ver = version()
    template = (ROOT / "site" / "index.html").read_text()
    tr = json.loads((ROOT / "site" / "tr.json").read_text())
    docs = ROOT / "docs"
    (docs / "tr").mkdir(exist_ok=True)
    for lang, out in (("en", docs / "index.html"), ("tr", docs / "tr" / "index.html")):
        page = build(lang, template, tr, ver)
        leftover = re.findall(r"\{[a-zA-Z_]+\}", page)
        assert not leftover, f"unfilled placeholders in {lang}: {leftover}"
        out.write_text(page)
        print(out.relative_to(ROOT), len(page.encode()) // 1024, "KB")
    alt = "".join(f'<xhtml:link rel="alternate" hreflang="{l}" href="{u}"/>' for l, u in (("en", SITE), ("tr", SITE + "tr/"), ("x-default", SITE)))
    urls = "".join(f"<url><loc>{u}</loc>{alt}</url>" for u in (SITE, SITE + "tr/"))
    (docs / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">{urls}</urlset>\n'
    )
    (docs / "robots.txt").write_text(f"User-agent: *\nAllow: /\nSitemap: {SITE}sitemap.xml\n")


if __name__ == "__main__":
    main()
