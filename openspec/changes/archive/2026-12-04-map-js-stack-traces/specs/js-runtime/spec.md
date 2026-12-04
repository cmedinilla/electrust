# Spec Delta

## ADDED Requirements

### Requirement: Source-mapped stack traces

When a bundle loaded from a `file:` location references an external source map with
`//# sourceMappingURL=`, the runtime SHALL report JS stack frames from that bundle at
their original source file, line and column. This SHALL apply both to `error.stack`
seen by JS (including errors logged by the event bridge) and to errors returned to the
host by bundle loading and ticking.

#### Scenario: Error logged from JS
- **WHEN** a bundle built from `src/App.tsx` with a map next to it catches an error thrown on line 12 of `App.tsx` and logs it with `console.error`
- **THEN** the logged stack names `src/App.tsx` at line 12 rather than a location in the bundle

#### Scenario: Throwing event listener
- **WHEN** an event listener in a mapped bundle throws during `dispatch_event`
- **THEN** the error logged through `console.error` names the original source file and line

#### Scenario: Uncaught error in a timer
- **WHEN** a timer callback in a mapped bundle throws
- **THEN** the error returned to the host by the tick names the original source file and line

#### Scenario: Error during bundle evaluation
- **WHEN** the top-level code of a mapped bundle throws while the bundle is loading
- **THEN** the load error names the original source file and line

### Requirement: Source map fallback

A frame SHALL keep its bundle location when the bundle has no `sourceMappingURL`, the
map cannot be read or parsed, or the map has no mapping for that location. A frame SHALL
keep the bundle file name, with the mapped line and column, when the original source the
map names does not exist on disk. A missing or invalid source map SHALL NOT make loading
or running the bundle fail.

#### Scenario: Map file missing
- **WHEN** a bundle references `app.js.map` but the file does not exist, and the bundle throws
- **THEN** the bundle still loads, and the error names the bundle file with its original line and column

#### Scenario: Corrupt map
- **WHEN** the map next to the bundle is not valid source map JSON
- **THEN** the bundle loads and runs normally, and stack frames name the bundle file

#### Scenario: Original source not on disk
- **WHEN** the map names `../src/App.tsx` but that file does not exist next to the bundle
- **THEN** the frame names the bundle file, with the line and column mapped through the map
