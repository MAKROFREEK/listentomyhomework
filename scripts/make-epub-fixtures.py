#!/usr/bin/env python3
"""Build the deterministic EPUB fixtures used by the parser tests."""

import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent / "tests/fixtures/epub"
DATE_TIME = (2024, 1, 1, 0, 0, 0)

CONTAINER = """<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"""

SINGLE_OPF = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Single Chapter Book</dc:title>
    <dc:creator>Ada Lovelace</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier id="bookid">urn:uuid:single-chapter</dc:identifier>
  </metadata>
  <manifest>
    <item id="chapter1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="chapter1"/>
  </spine>
</package>
"""

SINGLE_NCX = """<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head>
    <meta name="dtb:uid" content="urn:uuid:single-chapter"/>
  </head>
  <docTitle><text>Single Chapter Book</text></docTitle>
  <navMap>
    <navPoint id="nav1" playOrder="1">
      <navLabel><text>Chapter One</text></navLabel>
      <content src="chapter1.xhtml"/>
    </navPoint>
  </navMap>
</ncx>
"""

SINGLE_CHAPTER = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Chapter One</title></head>
  <body>
    <h1>Chapter One</h1>
    <p>Hello from a single chapter.</p>
  </body>
</html>
"""

RICH_OPF = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Rich Content Book</dc:title>
    <dc:creator>Katherine Johnson</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier id="bookid">urn:uuid:rich-content</dc:identifier>
  </metadata>
  <manifest>
    <item id="chapter1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="chapter1"/>
  </spine>
</package>
"""

RICH_NCX = """<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head>
    <meta name="dtb:uid" content="urn:uuid:rich-content"/>
  </head>
  <docTitle><text>Rich Content Book</text></docTitle>
  <navMap>
    <navPoint id="nav1" playOrder="1">
      <navLabel><text>Chapter Seven</text></navLabel>
      <content src="chapter1.xhtml"/>
    </navPoint>
  </navMap>
</ncx>
"""

RICH_CHAPTER = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Rich Content</title></head>
  <body>
    <section>
      <h1>Chapter Seven</h1>
      <h2>A heading with <em>emphasis</em></h2>
      <p>
        Plain prose with <strong>strong text</strong>, <em>italic text</em>,
        <code>inline_code()</code>, a <a href="#note">link</a>, and a
        <span class="dropcap">styled span</span> the block renderer ignores.
      </p>
      <p>One sentence.<br/>A hard line break follows.</p>
      <div>Inline only <b>container</b> stays one paragraph.</div>
      <h3>An ordered list</h3>
      <ol>
        <li>First item with <strong>weight</strong>.</li>
        <li>Second item.
          <ul>
            <li>Nested item one.</li>
            <li>Nested item two with <em>emphasis</em>.</li>
          </ul>
        </li>
        <li>Third item.</li>
      </ol>
      <h3>An unordered list</h3>
      <ul>
        <li>Alpha</li>
        <li>Beta</li>
      </ul>
      <blockquote>
        <p>A quoted paragraph that should keep its own visual treatment.</p>
      </blockquote>
      <h3>A code block</h3>
      <pre>fn main() {
    println!("kept verbatim");
}</pre>
      <figure>
        <img src="images/plate-1.png" alt="A plate of the harbour at dusk"/>
        <figcaption>The harbour at dusk.</figcaption>
      </figure>
      <figure>
        <img src="images/no-alt.png"/>
      </figure>
      <table>
        <tbody>
          <tr><th>Name</th><th>Value</th></tr>
          <tr><td>Alpha</td><td>1</td></tr>
        </tbody>
      </table>
      <hr/>
      <p>Closing paragraph.</p>
    </section>
  </body>
</html>
"""

MULTI_OPF = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Multi Chapter Book</dc:title>
    <dc:creator>Grace Hopper</dc:creator>
    <dc:creator>Alan Turing</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier id="bookid">urn:uuid:multi-chapter</dc:identifier>
  </metadata>
  <manifest>
    <item id="chapter1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="chapter2" href="chapter2.xhtml" media-type="application/xhtml+xml"/>
    <item id="chapter3" href="chapter3.xhtml" media-type="application/xhtml+xml"/>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  </manifest>
  <spine>
    <itemref idref="chapter1"/>
    <itemref idref="chapter2"/>
    <itemref idref="chapter3"/>
  </spine>
</package>
"""

MULTI_NAV = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"
      xmlns:epub="http://www.idpf.org/2007/ops">
  <head><title>Contents</title></head>
  <body>
    <nav epub:type="toc">
      <ol>
        <li><a href="chapter1.xhtml">Chapter One</a></li>
        <li>
          <a href="chapter2.xhtml#part">Chapter Two</a>
          <ol>
            <li><a href="chapter3.xhtml">Chapter Three</a></li>
          </ol>
        </li>
      </ol>
    </nav>
  </body>
</html>
"""

MULTI_CHAPTERS = {
    "chapter1.xhtml": """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Chapter One</title></head>
  <body>
    <h1>Chapter One</h1>
    <p>First chapter text.</p>
  </body>
</html>
""",
    "chapter2.xhtml": """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Chapter Two</title></head>
  <body>
    <h1 id="part">Chapter Two</h1>
    <p>Second chapter text.</p>
  </body>
</html>
""",
    "chapter3.xhtml": """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>Chapter Three</title></head>
  <body>
    <h1>Chapter Three</h1>
    <p>Third chapter text.</p>
  </body>
</html>
""",
}


def write_epub(path, entries):
    with zipfile.ZipFile(path, "w") as archive:
        mimetype = zipfile.ZipInfo("mimetype", DATE_TIME)
        mimetype.compress_type = zipfile.ZIP_STORED
        archive.writestr(mimetype, "application/epub+zip")

        for name, body in entries:
            info = zipfile.ZipInfo(name, DATE_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, body)


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    write_epub(
        ROOT / "single.epub",
        [
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", SINGLE_OPF),
            ("OEBPS/toc.ncx", SINGLE_NCX),
            ("OEBPS/chapter1.xhtml", SINGLE_CHAPTER),
        ],
    )
    write_epub(
        ROOT / "multi.epub",
        [
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", MULTI_OPF),
            ("OEBPS/nav.xhtml", MULTI_NAV),
            *[(f"OEBPS/{name}", body) for name, body in MULTI_CHAPTERS.items()],
        ],
    )
    write_epub(
        ROOT / "rich.epub",
        [
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", RICH_OPF),
            ("OEBPS/toc.ncx", RICH_NCX),
            ("OEBPS/chapter1.xhtml", RICH_CHAPTER),
        ],
    )


if __name__ == "__main__":
    main()
