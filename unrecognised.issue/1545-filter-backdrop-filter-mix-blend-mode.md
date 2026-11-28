# #1545 — filter / backdrop-filter / mix-blend-mode

Verdict: UNRECOGNISED.

The renderer has no filter, backdrop-filter, or mix-blend-mode painting pipeline. The properties are parsed enough to establish containing-block triggers, but no effect is composited, which is why `CSS.supports` reports them unsupported. This is an unimplemented rendering feature rather than a regression in an existing implementation.

No implementation or test is claimed for this issue in this pass.
