# Comparing our dot port with the real `dot`

`crates/re-graphviz/src/rank.rs` and `order.rs` port Graphviz's ranking and ordering (see `../../UPSTREAM_PATHS`).
This folder is how we check that they still give **exactly** what `dot` gives, layer by layer and position by position.

1. Get the Graphviz source of the version you want to compare with (the release tarball from graphviz.org, the one
   named in `../../UPSTREAM`, or a newer one when the upstream-watch issue asks for a review) and build only `dot`:

       tar xzf graphviz-X.Y.Z.tar.gz && mkdir gv-build && cd gv-build
       ../graphviz-X.Y.Z/configure --prefix=$PWD/../gv-inst --disable-ltdl --without-x --without-expat \
         --without-zlib --without-gdk --without-pangocairo --without-webp --without-poppler --without-rsvg \
         --without-ghostscript --without-glut --without-qt --without-gtk --without-gts
       make -j8 && make install        # the program is gv-inst/bin/dot_builtins (or dot)

2. Build our side and run the comparison:

       cargo build -p re-graphviz --example dotrank_cmp
       python3 crates/re-graphviz/tools/compare/compare.py --dot /path/to/dot_builtins --seeds 1-300

   `--file graph.dot` checks one graph (plain `"a"->"b";` lines, nodes numbered by first mention).

A newer `dot` that disagrees is the signal that the port needs review (or that a Graphviz change altered tie-breaking).
Last verified: Graphviz 16.1.2, Greek gods file, seeds 1-800 and a 5,600-node generated genealogy, all identical.

Sort-stability check (2026-11-24): in `balance_tb` the order of nodes with equal rank was reversed on purpose and the 600 seeds still
agreed with Graphviz 16.1.2, so the stable-sort assumption does not change the result on these graphs (the system `dot` 2.43 differs
from 16.1.2 on about 16% of them; compare only against the version in `../../UPSTREAM`).
