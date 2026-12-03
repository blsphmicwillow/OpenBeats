# Step graph

## Goal

Shape the dynamics of a step pattern (accents, ramps, ghost hits) without
opening the piano roll.

## Design

- src/model/stepGraph.ts is pure: `stepVelocity` reads the loudest note on a
  step, `setStepVelocities` sets every note on the given steps (clamped to
  0.02..1), and `paintLine` interpolates a drag so a fast sweep leaves no gaps.
- Store `setStepVelocities(channelId, points, coalesce)` edits the current
  pattern. The component calls `pushHistory(key)` on pointer down and passes
  the same coalesce key on every move, so a stroke is one undo step.
- `StepGraph` renders under the selected channel's row while `ui.stepGraph` is
  on (the rack header's **Graph** button). Its cells use the step buttons'
  width and gap, so each bar sits under its step.
- Bars are `role="slider"` with ↑/↓ for keyboard nudging. Alt+click resets to
  the default step velocity, 0.85.

## Tests

- stepGraph.test.ts: reading, setting, clamping and interpolation.
- scripts/qa-stepgraph.mjs: alignment, a drawn falling line, one-step undo.
