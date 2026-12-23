'use client'

import { useState } from 'react'
import { formatPoint, niceMax, timeTicks } from '@/lib/chart'
import type { FigurePoint } from '@/lib/server-figures'

const WIDTH = 1000
const HEIGHT = 120
const PAD_TOP = 6

export interface ChartLine {
  name: string
  points: FigurePoint[]
}

interface Plotted {
  x: number
  y: number
  time: number
  point: FigurePoint
}

/** Starts a new piece of line after a gap, so time without checks stays empty. */
function pathWithGaps(points: Plotted[], gapMs: number): string {
  let path = ''
  points.forEach(function (item, index) {
    let command = ' L'
    if (index === 0 || item.time - points[index - 1].time > gapMs) {
      command = ' M'
    }
    path = path + command + item.x.toFixed(1) + ' ' + item.y.toFixed(1)
  })
  return path.trim()
}

/** One graph with one or more lines on the same scale. `max` fixes the top, `limit` draws a dashed line. */
export default function MetricChart({
  title,
  lines,
  from,
  to,
  bucketSeconds,
  gapSeconds,
  timezone,
  format,
  max,
  limit,
  loading,
}: {
  title: string
  lines: ChartLine[]
  from: string
  to: string
  bucketSeconds: number
  gapSeconds: number
  timezone: string
  format: (value: number) => string
  max?: number
  limit?: number | null
  loading: boolean
}) {
  const [hover, setHover] = useState<number | null>(null)

  const bucketMs = bucketSeconds * 1000
  const daily = bucketSeconds >= 86400
  const start = new Date(from).getTime()
  const end = new Date(to).getTime()
  const span = Math.max(1, end - start)

  let highest = 0
  for (const line of lines) {
    for (const point of line.points) {
      highest = Math.max(highest, point.value)
    }
  }
  let top = max
  if (top === undefined) {
    top = niceMax(highest)
  }
  const scale = top

  function xFor(time: number): number {
    return (Math.min(span, Math.max(0, time - start)) / span) * WIDTH
  }

  function yFor(value: number): number {
    return PAD_TOP + (HEIGHT - PAD_TOP) * (1 - value / scale)
  }

  const plotted = lines.map(function (line) {
    return line.points.map(function (point) {
      const time = new Date(point.t).getTime()
      return { x: xFor(time + bucketMs / 2), y: yFor(point.value), time: time, point: point }
    })
  })
  let enough = false
  for (const points of plotted) {
    if (points.length >= 2) {
      enough = true
    }
  }

  const times = new Set<number>()
  for (const points of plotted) {
    for (const item of points) {
      times.add(item.time)
    }
  }
  const allTimes = Array.from(times)

  function onPointer(event: React.PointerEvent<SVGSVGElement>) {
    const box = event.currentTarget.getBoundingClientRect()
    const x = ((event.clientX - box.left) / box.width) * WIDTH
    let best: number | null = null
    let bestDistance = Infinity
    for (const time of allTimes) {
      const distance = Math.abs(xFor(time + bucketMs / 2) - x)
      if (distance < bestDistance) {
        bestDistance = distance
        best = time
      }
    }
    setHover(best)
  }

  function onLeave() {
    setHover(null)
  }

  const yTicks = [scale, scale / 2, 0]
  const xTicks = timeTicks(start, end, timezone)

  let plotClass = 'chart-plot'
  if (loading) {
    plotClass = 'chart-plot loading'
  }
  let limitLine = null
  if (limit && limit <= scale) {
    limitLine = <line x1={0} x2={WIDTH} y1={yFor(limit)} y2={yFor(limit)} className="chart-limit" />
  }

  let crosshair = null
  let tooltip = null
  if (hover !== null && times.has(hover)) {
    const x = xFor(hover + bucketMs / 2)
    let side = 'left'
    let place: React.CSSProperties = { left: (x / WIDTH) * 100 + '%' }
    if (x > WIDTH / 2) {
      side = 'right'
      place = { right: 100 - (x / WIDTH) * 100 + '%' }
    }
    crosshair = <line x1={x} x2={x} y1={0} y2={HEIGHT} className="chart-crosshair" />
    tooltip = (
      <div className={'chart-tooltip ' + side} style={place}>
        <span>{formatPoint(new Date(hover).toISOString(), timezone, daily)}</span>
        {lines.map(function (line, index) {
          const item = plotted[index].find(function (candidate) {
            return candidate.time === hover
          })
          if (!item) {
            return null
          }
          return (
            <strong className="chart-tooltip-row" key={line.name}>
              {lines.length > 1 && <i className={'chart-key series-' + (index + 1)} />}
              {format(item.point.value)}
              <small>
                {lines.length > 1 && line.name + ', '}peak {format(item.point.highest)}
              </small>
            </strong>
          )
        })}
      </div>
    )
  }

  return (
    <section className="response-chart-card metric-chart">
      <div className="response-chart-title">
        <h3>{title}</h3>
      </div>
      {lines.length > 1 && (
        <ul className="chart-legend">
          {lines.map(function (line, index) {
            return (
              <li key={line.name}>
                <i className={'chart-key series-' + (index + 1)} />
                <span>{line.name}</span>
              </li>
            )
          })}
        </ul>
      )}
      {!enough && <p className="chart-empty">Not enough checks yet for this period.</p>}
      {enough && (
        <div className="chart-body">
          <div className={plotClass}>
            <svg
              viewBox={'0 0 ' + WIDTH + ' ' + HEIGHT}
              preserveAspectRatio="none"
              role="img"
              aria-label={title}
              onPointerDown={onPointer}
              onPointerMove={onPointer}
              onPointerLeave={onLeave}
            >
              {yTicks.map(function (value) {
                let className = 'chart-grid'
                if (value === 0) {
                  className = 'chart-grid baseline'
                }
                return <line x1={0} x2={WIDTH} y1={yFor(value)} y2={yFor(value)} className={className} key={value} />
              })}
              {limitLine}
              {plotted.map(function (points, index) {
                return <path d={pathWithGaps(points, gapSeconds * 1000)} className={'chart-line series-' + (index + 1)} key={lines[index].name} />
              })}
              {crosshair}
            </svg>
            {tooltip}
            <div className="chart-y">
              {yTicks.map(function (value) {
                return (
                  <span style={{ top: (yFor(value) / HEIGHT) * 100 + '%' }} key={value}>
                    {format(value)}
                  </span>
                )
              })}
            </div>
          </div>
          <div className="chart-x">
            {xTicks.map(function (tick) {
              return (
                <span style={{ left: (xFor(tick.time) / WIDTH) * 100 + '%' }} key={tick.time}>
                  {tick.label}
                </span>
              )
            })}
          </div>
        </div>
      )}
    </section>
  )
}
