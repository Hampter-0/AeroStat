'use client'

import { useState } from 'react'
import { serverFigures } from '@/app/manage/(panel)/services/actions'
import { AlertTriangle, Cpu, Database, MemoryChip, Activity } from '@/components/icons'
import MetricChart, { type ChartLine } from '@/components/manage/services/MetricChart'
import { degreesLabel, percentLabel, speedLabel, type ServerFigures, type Space } from '@/lib/server-figures'
import type { ManageService } from '@/lib/services'
import { formatBytes } from '@/lib/system'
import { formatDateTimeShort, formatDuration } from '@/lib/time'

/** More lines than this can't be told apart. */
const MAX_LINES = 6

const RANGES = [
  { id: 'day', label: 'Day' },
  { id: 'week', label: 'Week' },
  { id: 'month', label: 'Month' },
  { id: 'year', label: 'Year' },
]

function toneFor(value: number | null, limit: number | null): string {
  if (value === null) {
    return 'gray'
  }
  if (limit !== null && value >= limit) {
    return 'amber'
  }
  return 'blue'
}

function Tile({ icon, tone, label, value, note }: { icon: React.ReactNode; tone: string; label: string; value: string; note: string }) {
  return (
    <div className="kpi-tile">
      <span className={'event-icon tone-' + tone}>{icon}</span>
      <div>
        <span>{label}</span>
        <strong>{value}</strong>
        <small>{note}</small>
      </div>
    </div>
  )
}

function SpaceMeter({ space, limit }: { space: Space; limit: number | null }) {
  let className = 'space-meter'
  if (limit !== null && space.percent >= limit) {
    className = 'space-meter over'
  }
  return (
    <span className={className} aria-hidden="true">
      <span style={{ width: space.percent + '%' }} />
    </span>
  )
}

/** The figures, graphs, disks, drives and GPUs of a server check. */
export default function ServerOverview({ service, initial, timezone }: { service: ManageService; initial: ServerFigures; timezone: string }) {
  const [loaded, setLoaded] = useState<ServerFigures | null>(null)
  const [range, setRange] = useState(initial.range)
  const [loading, setLoading] = useState(false)

  let data = initial
  if (loaded) {
    data = loaded
  }

  function chooseRange(next: string) {
    setRange(next)
    setLoading(true)
    serverFigures(service.id, next)
      .then(function (result) {
        setLoading(false)
        if (result) {
          setLoaded(result)
        }
      })
      .catch(function () {
        setLoading(false)
      })
  }

  const figures = data.figures
  if (!figures) {
    return (
      <section className="manage-panel">
        <h2>Server</h2>
        <p className="manage-empty">No figures yet. They show up after the first check that works.</p>
      </section>
    )
  }

  function linesOf(metric: string, keep?: string[]): ChartLine[] {
    const lines: ChartLine[] = []
    for (const series of data.series) {
      if (series.metric !== metric || (keep && !keep.includes(series.target))) {
        continue
      }
      lines.push({ name: series.target, points: series.points })
    }
    return lines.slice(0, MAX_LINES)
  }

  let fullest: Space | null = null
  for (const disk of figures.disks) {
    if (!fullest || disk.percent > fullest.percent) {
      fullest = disk
    }
  }
  const shownDisks = figures.disks
    .slice()
    .sort(function (a, b) {
      return b.percent - a.percent
    })
    .slice(0, MAX_LINES)
    .map(function (disk) {
      return disk.name
    })
  let diskTitle = 'Disk space'
  if (figures.disks.length > MAX_LINES) {
    diskTitle = 'Disk space, the ' + MAX_LINES + ' fullest'
  }

  let cores = ''
  if (figures.cores === 1) {
    cores = '1 core'
  } else if (figures.cores !== null) {
    cores = figures.cores + ' cores'
  }
  let cpuText = '–'
  let cpuNote = 'known after the second check'
  if (figures.cpu !== null) {
    cpuText = percentLabel(figures.cpu)
    cpuNote = cores
    if (figures.load) {
      cpuNote = 'load ' + figures.load[0].toFixed(2) + ' on ' + cores
    }
  }
  let memoryText = '–'
  let memoryNote = 'not known'
  let memoryValue: number | null = null
  if (figures.memory) {
    memoryValue = figures.memory.percent
    memoryText = percentLabel(figures.memory.percent)
    memoryNote = formatBytes(figures.memory.used) + ' of ' + formatBytes(figures.memory.total)
  }
  let diskText = '–'
  let diskNote = 'not known'
  let diskValue: number | null = null
  if (fullest) {
    diskValue = fullest.percent
    diskText = percentLabel(fullest.percent)
    diskNote = fullest.name
    if (figures.disks.length > 1) {
      diskNote = fullest.name + ', the fullest of ' + figures.disks.length
    }
  }
  let networkText = '–'
  let networkNote = 'known after the second check'
  if (figures.received !== null && figures.sent !== null) {
    networkText = speedLabel(figures.received)
    networkNote = 'received, ' + speedLabel(figures.sent) + ' sent'
  }

  const about: string[] = []
  if (figures.host) {
    about.push(figures.host)
  }
  if (figures.system) {
    about.push(figures.system)
  }
  if (figures.booted_at !== null && data.read_at) {
    about.push('running for ' + formatDuration(new Date(data.read_at).getTime() - figures.booted_at * 1000))
  }

  const network: ChartLine[] = []
  for (const line of linesOf('received')) {
    network.push({ name: 'Received', points: line.points })
  }
  for (const line of linesOf('sent')) {
    network.push({ name: 'Sent', points: line.points })
  }

  const charts: { title: string; lines: ChartLine[]; format: (value: number) => string; max?: number; limit?: number | null }[] = [
    { title: 'CPU', lines: linesOf('cpu'), format: percentLabel, max: 100, limit: service.cpu_limit },
    { title: 'Memory', lines: linesOf('memory'), format: percentLabel, max: 100, limit: service.memory_limit },
    { title: diskTitle, lines: linesOf('disk', shownDisks), format: percentLabel, max: 100, limit: service.disk_limit },
    { title: 'Network', lines: network, format: speedLabel },
  ]
  if (figures.drives.length > 0) {
    charts.push({ title: 'Drive temperature', lines: linesOf('drive_temperature'), format: degreesLabel, max: 100, limit: service.temperature_limit })
  }
  if (figures.gpus.length > 0) {
    charts.push({ title: 'GPU usage', lines: linesOf('gpu'), format: percentLabel, max: 100 })
    charts.push({ title: 'GPU memory', lines: linesOf('gpu_memory'), format: percentLabel, max: 100 })
    charts.push({ title: 'GPU temperature', lines: linesOf('gpu_temperature'), format: degreesLabel, max: 120, limit: service.temperature_limit })
  }
  const gapSeconds = Math.max(data.bucket_seconds * 3, service.check_interval_seconds * 2.5)

  return (
    <>
      {data.warnings.length > 0 && (
        <section className="manage-panel dashboard-warning">
          <h2>
            <AlertTriangle size={16} /> Over a limit
          </h2>
          <ul className="server-notes">
            {data.warnings.map(function (warning) {
              return (
                <li key={warning.message}>
                  {warning.message}, since {formatDateTimeShort(warning.started_at, timezone)}
                </li>
              )
            })}
          </ul>
        </section>
      )}
      {about.length > 0 && <p className="server-about">{about.join(' - ')}</p>}
      <section className="dashboard-stats" aria-label="Server">
        <Tile icon={<Cpu />} tone={toneFor(figures.cpu, service.cpu_limit)} label="CPU" value={cpuText} note={cpuNote} />
        <Tile icon={<MemoryChip />} tone={toneFor(memoryValue, service.memory_limit)} label="Memory" value={memoryText} note={memoryNote} />
        <Tile icon={<Database />} tone={toneFor(diskValue, service.disk_limit)} label="Disk space" value={diskText} note={diskNote} />
        <Tile icon={<Activity />} tone="blue" label="Network" value={networkText} note={networkNote} />
      </section>
      {figures.problems.length > 0 && (
        <section className="manage-panel">
          <h2>Extra exporters</h2>
          <ul className="server-notes">
            {figures.problems.map(function (problem) {
              return <li key={problem}>{problem}</li>
            })}
          </ul>
        </section>
      )}
      <div className="server-charts-head">
        <h2>Graphs</h2>
        <div className="chart-tabs" role="tablist" aria-label="Time range">
          {RANGES.map(function (option) {
            let className = ''
            if (option.id === range) {
              className = 'active'
            }
            return (
              <button
                type="button"
                role="tab"
                aria-selected={option.id === range}
                className={className}
                key={option.id}
                onClick={function () {
                  chooseRange(option.id)
                }}
              >
                {option.label}
              </button>
            )
          })}
        </div>
      </div>
      <div className="server-charts">
        {charts.map(function (chart) {
          return (
            <MetricChart
              key={chart.title}
              title={chart.title}
              lines={chart.lines}
              from={data.from}
              to={data.to}
              bucketSeconds={data.bucket_seconds}
              gapSeconds={gapSeconds}
              timezone={timezone}
              format={chart.format}
              max={chart.max}
              limit={chart.limit}
              loading={loading}
            />
          )
        })}
      </div>
      {figures.disks.length > 0 && (
        <section className="manage-panel">
          <h2>Disks</h2>
          <div className="server-table">
            {figures.disks.map(function (disk) {
              return (
                <div className="server-table-row" key={disk.name}>
                  <strong>{disk.name}</strong>
                  <SpaceMeter space={disk} limit={service.disk_limit} />
                  <span>
                    {percentLabel(disk.percent)}, {formatBytes(disk.used)} of {formatBytes(disk.total)}
                  </span>
                </div>
              )
            })}
          </div>
        </section>
      )}
      {figures.drives.length > 0 && (
        <section className="manage-panel">
          <h2>Drives</h2>
          <div className="server-table">
            {figures.drives.map(function (drive) {
              let health = 'Health not known'
              if (drive.healthy === true) {
                health = 'Healthy'
              } else if (drive.healthy === false) {
                health = 'Failing'
              }
              const parts = [health]
              if (drive.temperature !== null) {
                parts.push(degreesLabel(drive.temperature))
              }
              if (drive.worn !== null) {
                parts.push(percentLabel(drive.worn) + ' of its life used')
              }
              return (
                <div className="server-table-row" key={drive.name}>
                  <strong>{drive.name}</strong>
                  <span>{drive.model}</span>
                  <span>{parts.join(', ')}</span>
                </div>
              )
            })}
          </div>
        </section>
      )}
      {figures.gpus.length > 0 && (
        <section className="manage-panel">
          <h2>GPUs</h2>
          <div className="server-table">
            {figures.gpus.map(function (gpu) {
              const parts: string[] = []
              if (gpu.busy !== null) {
                parts.push(percentLabel(gpu.busy) + ' busy')
              }
              if (gpu.temperature !== null) {
                parts.push(degreesLabel(gpu.temperature))
              }
              let memory = ''
              if (gpu.memory) {
                memory = formatBytes(gpu.memory.used) + ' of ' + formatBytes(gpu.memory.total) + ' memory'
              }
              return (
                <div className="server-table-row" key={gpu.name}>
                  <strong>{gpu.name}</strong>
                  <span>{memory}</span>
                  <span>{parts.join(', ')}</span>
                </div>
              )
            })}
          </div>
        </section>
      )}
    </>
  )
}
