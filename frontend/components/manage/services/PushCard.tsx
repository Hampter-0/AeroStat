'use client'

import { CopyField } from '@/components/manage/services/BadgeCard'

export default function PushCard({ pushUrl, lastPushText }: { pushUrl: string; lastPushText: string | null }) {
  let lastText = 'No heartbeat has arrived yet.'
  if (lastPushText) {
    lastText = 'The last heartbeat arrived ' + lastPushText + '.'
  }
  const curl = 'curl -fsS ' + pushUrl
  const cron = '*/5 * * * * ' + curl + ' > /dev/null'
  const down = 'curl -fsS "' + pushUrl + '?status=down&msg=Backup%20failed"'

  return (
    <section className="manage-panel badge-card">
      <h2>Push URL</h2>
      <p className="card-status">
        Call this URL from your service or cron job, at least once per interval. {lastText} Anyone with the URL can send heartbeats, so keep it private.
      </p>
      <div className="copy-fields">
        <CopyField label="Push URL" value={pushUrl} />
        <CopyField label="curl" value={curl} />
        <CopyField label="Cron, every 5 minutes" value={cron} />
        <CopyField label="Report a problem" value={down} />
      </div>
      <p className="field-hint">
        GET and POST both work. Add ping=123 to show a response time in milliseconds.
      </p>
    </section>
  )
}
