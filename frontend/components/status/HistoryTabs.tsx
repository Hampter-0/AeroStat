import { PageLink } from '@/components/PageBase'

export default function HistoryTabs({ active }: { active: 'incidents' | 'uptime' }) {
  let incidentsClass = 'history-tab'
  let uptimeClass = 'history-tab'
  if (active === 'incidents') {
    incidentsClass = 'history-tab active'
  } else {
    uptimeClass = 'history-tab active'
  }
  return (
    <nav className="history-tabs" aria-label="History">
      <PageLink href="/incidents" className={incidentsClass}>
        Incidents
      </PageLink>
      <PageLink href="/uptime" className={uptimeClass}>
        Uptime
      </PageLink>
    </nav>
  )
}
