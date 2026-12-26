# Local Aeris UI patch

Vendored from `ClaralightDesign/Aeris-UI` revision
`749f67e5ffe85a80fcc1b67872469bfac38acfcd` (crate `aeris-ui` and its
`rolling-digits` path dependency).

Changes relative to upstream:

- `src/device/router.rs`: widen the custom-route back gesture edge from
  3 apx (~19 px on Band 10 Pro) to 8 apx (~50 px) so right-swipe back is not
  limited to an almost unhittable strip at the far left edge. The gesture
  still uses the native Aeris interactive router transition and remains
  available only on child routes.
