# Vendored taffy

This is taffy 0.13.0 from crates.io (MIT, see LICENSE-MIT), vendored because
GPUI pins that version and its measurement cache makes deeply nested flex
columns re-measure their whole subtree at every level: a column is measured
both with and without a definite parent width, the two answers land in the
same cache slot with different keys, and keeping one answer per slot made
them evict each other. Layout cost doubled per nesting level (18 nested
columns over two short texts took over three million leaf measurements).

The only source change is in `src/tree/cache.rs`: each of the nine measure
slots keeps two entries instead of one. Key comparison is unchanged, so a
cached answer is only reused for exactly the inputs it was computed from.
`Cargo.toml` drops the dev-dependencies, bench, example and workspace
sections of the published crate; nothing else differs from the release.

When the taffy pin next moves: check whether the new version keeps both
answers (upstream redesigned this cache after 0.13, so a newer pin may make
this vendor copy unnecessary), run the nested columns check in Koko's native
build checks (`apps/gpuix/native/nested-columns-test.py` in the Koko repo),
and delete this directory plus the path dependency in `crates/gpui/Cargo.toml` if it passes
against the unpatched release.
