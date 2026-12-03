# Spike #469: do clipboard managers fetch content as soon as it is advertised?

Throwaway prototypes, not shipped:
- `crates/mickey/examples/lazy_clipboard.rs`: Wayland (wlr data-control). It offers text without reading it and logs which process asks (the reader of the pipe, found in /proc). `--secret` also offers `x-kde-passwordManagerHint`.
- `spike/lazy_clipboard.ps1`: Windows delayed rendering. It logs `WM_RENDERFORMAT` and the process holding the clipboard open. `-Exclude` sets the history-exclusion formats.

Results are in PRD 0011 *Discoveries* and on #605.
