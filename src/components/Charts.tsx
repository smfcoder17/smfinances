import { money0 } from "../lib/format";

/** Barres verticales simples (dépenses par mois). */
export function Bars({ labels, values, compare, height = 140 }: { labels: string[]; values: number[]; compare?: number[]; height?: number }) {
  const max = Math.max(...values, ...(compare ?? [])) * 1.1;
  const w = 100 / values.length;
  return (
    <svg viewBox={`0 0 100 ${height / 3}`} className="chart" preserveAspectRatio="none" role="img" aria-label="Dépenses par mois">
      {values.map((v, i) => {
        const h = (v / max) * (height / 3 - 8);
        return (
          <g key={i}>
            <rect x={i * w + w * 0.2} y={height / 3 - 6 - h} width={w * 0.6} height={h} rx="0.8" className={i === values.length - 1 ? "bar accent" : "bar"}>
              <title>{`${labels[i]} : ${money0(v)}`}</title>
            </rect>
            {compare && (
              <line x1={i * w + w * 0.12} x2={i * w + w * 0.88} y1={height / 3 - 6 - (compare[i] / max) * (height / 3 - 8)} y2={height / 3 - 6 - (compare[i] / max) * (height / 3 - 8)} className="ref" />
            )}
          </g>
        );
      })}
    </svg>
  );
}

export function BarLabels({ labels }: { labels: string[] }) {
  return (
    <div className="bar-labels">
      {labels.map((l) => (
        <span key={l}>{l}</span>
      ))}
    </div>
  );
}

/** Courbe de projection avec scénario. */
export function Projection({ base, scenario, labels }: { base: number[]; scenario: number[]; labels: string[] }) {
  const all = [...base, ...scenario];
  const min = Math.min(...all) * 0.95;
  const max = Math.max(...all) * 1.03;
  const W = 1000, H = 260, L = 64, B = 24;
  const x = (i: number) => L + (i / (base.length - 1)) * (W - L - 12);
  const y = (v: number) => 28 + (1 - (v - min) / (max - min)) * (H - B - 28);
  const path = (s: number[]) => s.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(" ");
  const ticks = [min, (min + max) / 2, max];
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="chart wide" role="img" aria-label="Projection de l'épargne sur 12 mois">
      {ticks.map((t) => (
        <g key={t}>
          <line x1={L} x2={W - 12} y1={y(t)} y2={y(t)} className="grid" />
          <text x={L - 8} y={y(t) + 4} textAnchor="end" className="tick">{money0(Math.round(t / 100) * 100)}</text>
        </g>
      ))}
      {labels.map((l, i) => (i % 2 === 0 ? <text key={l + i} x={x(i)} y={H - 6} textAnchor="middle" className="tick">{l}</text> : null))}
      <path d={path(base)} className="line base" />
      <path d={path(scenario)} className="line scen" />
      <circle cx={x(scenario.length - 1)} cy={y(scenario.at(-1)!)} r="4" className="dot" />
      <text x={x(scenario.length - 1) - 6} y={y(scenario.at(-1)!) - 10} textAnchor="end" className="tick strong">{money0(scenario.at(-1)!)}</text>
    </svg>
  );
}

export function Progress({ value }: { value: number }) {
  return (
    <div className="progress" role="progressbar" aria-valuenow={Math.round(value * 100)} aria-valuemin={0} aria-valuemax={100}>
      <div style={{ width: `${Math.min(100, value * 100)}%` }} />
    </div>
  );
}

export function Spark({ values }: { values: number[] }) {
  const min = Math.min(...values), max = Math.max(...values);
  const pts = values.map((v, i) => `${(i / (values.length - 1)) * 100},${28 - ((v - min) / (max - min || 1)) * 24}`).join(" ");
  return (
    <svg viewBox="0 0 100 30" className="spark" preserveAspectRatio="none" aria-hidden="true">
      <polyline points={pts} />
    </svg>
  );
}
