import Link from 'next/link'
import Table from '@/components/manage/Table'
import { redirect } from 'next/navigation'
import type { ReactNode } from 'react'
import { AlertTriangle, Check, Clock, Cpu, Database, ExternalLink, Layers, MemoryChip, Package, Terminal } from '@/components/icons'
import BackupsPanel from '@/components/manage/system/BackupsPanel'
import ApiKeysPanel from '@/components/manage/system/ApiKeysPanel'
import CheckLogPanel from '@/components/manage/system/CheckLogPanel'
import DeliveriesPanel from '@/components/manage/system/DeliveriesPanel'
import UpdateCheck from '@/components/manage/system/UpdateCheck'
import type { ApiKey } from '@/lib/api-keys'
import type { BackupsView } from '@/lib/backups'
import { checkLogApiPath, readCheckLogQuery, type CheckLog } from '@/lib/checks'
import { DELIVERY_DEFAULT_PER_PAGE, DELIVERY_PER_PAGE_OPTIONS, deliveriesApiPath, type DeliveryList, type DeliveryQuery } from '@/lib/deliveries'
import { getSiteConfig } from '@/lib/branding'
import { can, manageFetch, requireUser } from '@/lib/manage'
import { formatBytes, formatCount, formatMs, type SystemInfo } from '@/lib/system'
import { currentTimeMs, formatAgo, formatDateTimeShort, formatDuration } from '@/lib/time'
import { getVersionInfo } from '@/lib/version'
import type { UpdaterState } from '@/lib/updater'
import PageHeader from '@/components/manage/PageHeader'
import LiveRefresh from '@/components/LiveRefresh'
import { when } from '@/lib/when'

export const metadata = {
  title: 'System',
}

const TABS = [
  { id: 'overview', label: 'Overview' },
  { id: 'updates', label: 'Updates' },
  { id: 'health', label: 'Health' },
  { id: 'backups', label: 'Backups' },
  { id: 'checks', label: 'Check log' },
  { id: 'deliveries', label: 'Deliveries' },
  { id: 'api-keys', label: 'API keys' },
]

const CHECK_STALE_MS = 30 * 60000

function InfoTile({ icon, label, value, note }: { icon: ReactNode; label: string; value: string; note?: string }) {
  return (
    <div className="info-tile">
      <span className="info-tile-icon">{icon}</span>
      <div>
        <span>{label}</span>
        <strong>{value}</strong>
        {note && <small>{note}</small>}
      </div>
    </div>
  )
}

function HealthTile({ ok, label, value, note }: { ok: boolean; label: string; value: string; note: string }) {
  let className = 'health-tile ok'
  let icon = <Check size={14} />
  if (!ok) {
    className = 'health-tile warn'
    icon = <AlertTriangle size={14} />
  }
  return (
    <div className={className}>
      <span className="health-tile-icon">{icon}</span>
      <div>
        <span>{label}</span>
        <strong>{value}</strong>
        {note && <small>{note}</small>}
      </div>
    </div>
  )
}

interface SystemParams {
  tab?: string
  channel?: string
  failed?: string
  page?: string
  q?: string
  per_page?: string
  service?: string
  status?: string
  from?: string
  to?: string
}

export default async function SystemPage({ searchParams }: { searchParams: Promise<SystemParams> }) {
  const user = await requireUser()
  if (!can(user, 'system.view')) {
    redirect('/manage')
  }
  const params = await searchParams
  const { tab, channel, failed, page, q, per_page } = params
  const tabs = []
  for (const option of TABS) {
    if (option.id === 'backups' && !can(user, 'system.backups')) {
      continue
    }
    if (option.id === 'checks' && !can(user, 'services.view')) {
      continue
    }
    if (option.id === 'deliveries' && !can(user, 'system.deliveries')) {
      continue
    }
    if (option.id === 'api-keys' && !can(user, 'system.api_keys')) {
      continue
    }
    tabs.push(option)
  }
  let activeTab = 'overview'
  for (const option of tabs) {
    if (option.id === tab) {
      activeTab = option.id
    }
  }

  let deliveryPerPage = DELIVERY_DEFAULT_PER_PAGE
  if (DELIVERY_PER_PAGE_OPTIONS.includes(Number(per_page))) {
    deliveryPerPage = Number(per_page)
  }
  let deliverySearch = ''
  if (q) {
    deliverySearch = q.trim().slice(0, 100)
  }
  const deliveryQuery: DeliveryQuery = {
    channel: channel || '',
    failed: failed === '1',
    q: deliverySearch,
    page: Math.max(1, Number(page) || 1),
    perPage: deliveryPerPage,
  }
  const checkLogQuery = readCheckLogQuery(params)
  const [{ timezone }, backups, deliveries, checkLog, apiKeys, system, version, updater] = await Promise.all([
    getSiteConfig(),
    when(activeTab === 'backups', function () {
      return manageFetch<BackupsView>('/backups')
    }),
    when(activeTab === 'deliveries', function () {
      return manageFetch<DeliveryList>(deliveriesApiPath(deliveryQuery))
    }),
    when(activeTab === 'checks', function () {
      return manageFetch<CheckLog>(checkLogApiPath(checkLogQuery))
    }),
    when(activeTab === 'api-keys', function () {
      return manageFetch<ApiKey[]>('/api-keys')
    }),
    manageFetch<SystemInfo>('/system'),
    getVersionInfo(),
    when(activeTab === 'updates', function () {
      return manageFetch<UpdaterState>('/system/update').catch(function () {
        return null
      })
    }),
  ])
  const now = currentTimeMs()
  const overview = system.overview

  let memoryValue = 'Unknown'
  if (overview.memory_total_bytes !== null && overview.memory_used_bytes !== null) {
    const percent = ((overview.memory_used_bytes / overview.memory_total_bytes) * 100).toFixed(1)
    memoryValue = formatBytes(overview.memory_used_bytes) + ' / ' + formatBytes(overview.memory_total_bytes) + ' (' + percent + '%)'
  }
  let memoryNote = ''
  if (overview.process_memory_bytes !== null) {
    memoryNote = formatBytes(overview.process_memory_bytes) + ' used by the AeroStatus backend'
  }

  let cpuValue = 'Unknown'
  if (overview.cpu) {
    cpuValue = overview.cpu
  }
  let kernelValue = 'Unknown'
  if (overview.kernel) {
    kernelValue = overview.kernel
  }
  let containerValue = 'Not in Docker'
  if (overview.in_docker) {
    containerValue = 'Docker'
  }
  let postgresValue = 'Unknown'
  if (overview.postgres_version) {
    postgresValue = 'PostgreSQL ' + overview.postgres_version
  }
  let redisValue = 'Unknown'
  if (overview.redis_version) {
    redisValue = 'Redis ' + overview.redis_version
  }

  const health = system.health
  let redisNote = 'Time for one request to Redis'
  if (health.redis_ms === null) {
    redisNote = 'Redis can’t be reached. Sign-in limits are counted in memory until it is back'
  }
  const postgresMajor = parseInt(overview.postgres_version || '', 10)
  let postgresOk = true
  let postgresTileValue = 'Unknown'
  let postgresNote = 'AeroStatus supports PostgreSQL 16 and newer'
  if (!Number.isNaN(postgresMajor)) {
    postgresTileValue = String(postgresMajor)
    if (postgresMajor < 16) {
      postgresOk = false
      postgresNote = 'AeroStatus supports PostgreSQL 16 and newer. Update your database to keep getting new features and fixes'
    }
  }
  let passwordValue = 'Changed'
  let passwordNote = ''
  if (health.default_db_password) {
    passwordValue = 'change_me'
    passwordNote = 'The database still uses the example password. Pick a new one, see Updating in the docs'
  }
  const migrationsOk = health.migrations_applied === health.migrations_total
  let migrationsNote = 'Some migrations did not run. Check the backend logs'
  if (migrationsOk) {
    migrationsNote = 'The database schema is up to date'
  }
  let versionCheckedText = ''
  let versionCheckedAt = ''
  if (version && version.checked_at) {
    versionCheckedText = formatAgo(now - new Date(version.checked_at).getTime())
    versionCheckedAt = formatDateTimeShort(version.checked_at, timezone)
  }
  let lastCheckValue = 'Never'
  let lastCheckOk = system.counts.services === 0
  let lastCheckNote = 'Add a service to start checking'
  if (health.last_check_at) {
    const age = now - new Date(health.last_check_at).getTime()
    lastCheckValue = formatAgo(age)
    lastCheckOk = age < CHECK_STALE_MS
    lastCheckNote = 'The checker runs every 5 seconds and checks services when they are due'
    if (!lastCheckOk) {
      lastCheckNote = 'No check in the last 30 minutes. Is the backend running?'
    }
  }

  return (
    <div className="manage-page">
      <PageHeader title="System" description="The server AeroStatus runs on, its version and its health." />

      <nav className="settings-tabs" aria-label="System sections">
        {tabs.map(function (option) {
          let className = ''
          if (option.id === activeTab) {
            className = 'active'
          }
          return (
            <Link href={'/manage/system?tab=' + option.id} className={className} key={option.id}>
              {option.label}
            </Link>
          )
        })}
      </nav>

      {activeTab === 'overview' && (
        <>
          <section className="manage-panel">
            <h2>Server</h2>
            <div className="info-grid">
              <InfoTile icon={<Cpu />} label={'CPU (' + overview.cpu_cores + ' cores)'} value={cpuValue} />
              <InfoTile icon={<MemoryChip />} label="Memory" value={memoryValue} note={memoryNote} />
              <InfoTile icon={<Terminal />} label={'Kernel (' + overview.arch + ')'} value={kernelValue} />
              <InfoTile icon={<Package />} label="Runs in" value={containerValue} />
              <InfoTile
                icon={<Clock />}
                label="Backend uptime"
                value={formatDuration(now - new Date(overview.started_at).getTime())}
                note={'Since ' + formatDateTimeShort(overview.started_at, timezone)}
              />
              <InfoTile icon={<Check size={18} />} label="AeroStatus" value={'v' + overview.version} />
            </div>
          </section>

          <section className="manage-panel">
            <h2>Database and cache</h2>
            <div className="info-grid">
              <InfoTile icon={<Database />} label="Database" value={postgresValue} note={formatBytes(overview.database_size_bytes) + ' on disk'} />
              <InfoTile icon={<Layers />} label="Cache" value={redisValue} note={formatBytes(overview.redis_memory_bytes) + ' in memory'} />
            </div>
          </section>

          <section className="manage-panel">
            <h2>Statistics</h2>
            <div className="count-grid">
              <div className="stat-tile">
                <span>Users</span>
                <strong>{formatCount(system.counts.users)}</strong>
              </div>
              <div className="stat-tile">
                <span>Services</span>
                <strong>{formatCount(system.counts.services)}</strong>
                <small>in {system.counts.groups} groups</small>
              </div>
              <div className="stat-tile">
                <span>Incidents</span>
                <strong>{formatCount(system.counts.incidents)}</strong>
                <small>{system.counts.ongoing_incidents} ongoing</small>
              </div>
              <div className="stat-tile">
                <span>Maintenance</span>
                <strong>{formatCount(system.counts.maintenance)}</strong>
              </div>
              <div className="stat-tile">
                <span>Checks stored</span>
                <strong>{formatCount(system.counts.checks_stored)}</strong>
              </div>
              <div className="stat-tile">
                <span>Activity log</span>
                <strong>{formatCount(system.counts.activity_entries)}</strong>
                <small>entries</small>
              </div>
            </div>
          </section>
        </>
      )}

      {activeTab === 'updates' && (
        <>
          {version && (
            <section className="manage-panel">
              <h2>Version</h2>
              <UpdateCheck version={version} checkedText={versionCheckedText} checkedAt={versionCheckedAt} updater={updater} isAdmin={user.is_admin} />
            </section>
          )}

          <section className="manage-panel activity-panel">
            <div className="activity-bar">
              <h2>Version history</h2>
            </div>
            {system.history.length === 0 && <p className="manage-empty activity-empty">No releases found yet. Check for updates to load them.</p>}
            {system.history.length > 0 && (
              <Table columns={[{ label: 'Version' }, { label: 'Released' }, { label: 'Running here since' }, { label: 'Release notes', hidden: true }]} className="history-table" scroll>
                    {system.history.map(function (entry) {
                      let released = '–'
                      if (entry.published_at) {
                        released = formatDateTimeShort(entry.published_at, timezone)
                      }
                      let installed = 'Not installed'
                      if (entry.installed_at) {
                        installed = formatDateTimeShort(entry.installed_at, timezone)
                      }
                      return (
                        <tr key={entry.version}>
                          <td>
                            <code>v{entry.version}</code>
                            {entry.version === overview.version && <span className="chip admin">Current</span>}
                          </td>
                          <td>{released}</td>
                          <td>{installed}</td>
                          <td className="history-link">
                            {entry.url && (
                              <a href={entry.url} target="_blank" rel="noreferrer" className="link-button">
                                Notes <ExternalLink />
                              </a>
                            )}
                          </td>
                        </tr>
                      )
                    })}
              </Table>
            )}
          </section>
        </>
      )}


      {activeTab === 'health' && (
        <section className="manage-panel">
          <h2>Health</h2>
          <div className="info-grid">
            <HealthTile
              ok={migrationsOk}
              label="Database migrations"
              value={health.migrations_applied + ' / ' + health.migrations_total}
              note={migrationsNote}
            />
            <HealthTile
              ok={health.database_ms !== null}
              label="Database response"
              value={formatMs(health.database_ms)}
              note="Time for one query to PostgreSQL"
            />
            <HealthTile
              ok={health.redis_ms !== null}
              label="Cache response"
              value={formatMs(health.redis_ms)}
              note={redisNote}
            />
            <HealthTile ok={postgresOk} label="PostgreSQL version" value={postgresTileValue} note={postgresNote} />
            <HealthTile ok={lastCheckOk} label="Last service check" value={lastCheckValue} note={lastCheckNote} />
            <HealthTile ok={!health.default_db_password} label="Database password" value={passwordValue} note={passwordNote} />
          </div>
        </section>
      )}
      {activeTab === 'backups' && backups && <BackupsPanel data={backups} timezone={timezone} isAdmin={user.is_admin} />}

      {activeTab === 'checks' && checkLog && <CheckLogPanel data={checkLog} query={checkLogQuery} timezone={timezone} />}
      {activeTab === 'checks' && checkLogQuery.page === 1 && <LiveRefresh url="/manage/live" types={['check']} gapMs={3000} />}

      {activeTab === 'deliveries' && deliveries && (
        <DeliveriesPanel
          data={deliveries}
          query={deliveryQuery}
          timezone={timezone}
          canRetry={can(user, 'system.deliveries_retry')}
        />
      )}

      {activeTab === 'api-keys' && apiKeys && <ApiKeysPanel keys={apiKeys} timezone={timezone} now={now} />}

    </div>
  )
}

