import { useRef } from 'react';
import { useT } from '../i18n/useT';
import { clampVelocity, paintLine, stepVelocity } from '../model/stepGraph';
import type { Channel, Note } from '../model/types';
import { useApp } from '../store';

const CELL = 19;
const GAP = 2;

/**
 * Velocity bars under a channel's steps. Drag across them to draw velocities;
 * Alt+click resets a step to the default. Empty steps have no bar.
 */
export function StepGraph({ channel, notes, totalSteps }: { channel: Channel; notes: Note[]; totalSteps: number }) {
  const t = useT();
  const last = useRef<{ step: number; vel: number } | null>(null);
  const key = `graph:${channel.id}`;

  const pointAt = (e: React.PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const step = Math.max(0, Math.min(totalSteps - 1, Math.floor((e.clientX - rect.left) / (CELL + GAP))));
    const vel = clampVelocity(1 - (e.clientY - rect.top) / rect.height);
    return { step, vel };
  };

  const paint = (points: { step: number; vel: number }[]) =>
    useApp.getState().setStepVelocities(channel.id, points, key);

  return (
    <div className="step-graph" role="group" aria-label={t('{channel} velocity graph', { channel: channel.name })}>
      <span className="step-graph-label">{t('Velocity')}</span>
      <div
        className="step-graph-cells"
        onPointerDown={(e) => {
          e.preventDefault();
          e.stopPropagation();
          e.currentTarget.setPointerCapture(e.pointerId);
          useApp.getState().pushHistory(key);
          const point = pointAt(e);
          if (e.altKey) point.vel = 0.85;
          last.current = point;
          paint([point]);
        }}
        onPointerMove={(e) => {
          if (!last.current) return;
          const point = pointAt(e);
          paint(paintLine(last.current, point));
          last.current = point;
        }}
        onPointerUp={() => (last.current = null)}
        onPointerCancel={() => (last.current = null)}
      >
        {Array.from({ length: totalSteps }, (_, step) => {
          const vel = stepVelocity(notes, step);
          return (
            <div
              key={step}
              className={`graph-cell ${step % 4 === 0 ? 'beat' : ''} ${vel === null ? 'empty' : ''}`}
              role={vel === null ? undefined : 'slider'}
              tabIndex={vel === null ? undefined : -1}
              aria-label={vel === null ? undefined : t('Step {step} velocity', { step: step + 1 })}
              aria-valuemin={vel === null ? undefined : 0}
              aria-valuemax={vel === null ? undefined : 100}
              aria-valuenow={vel === null ? undefined : Math.round(vel * 100)}
              onKeyDown={(e) => {
                if (vel === null) return;
                const delta = e.key === 'ArrowUp' ? 0.05 : e.key === 'ArrowDown' ? -0.05 : 0;
                if (!delta) return;
                e.preventDefault();
                paint([{ step, vel: vel + delta }]);
              }}
              title={vel === null ? undefined : `${step + 1}: ${Math.round(vel * 100)}%`}
            >
              {vel !== null && <span className="graph-bar" style={{ height: `${vel * 100}%` }} />}
            </div>
          );
        })}
      </div>
    </div>
  );
}
