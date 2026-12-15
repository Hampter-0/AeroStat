'use client'

import { CopyField } from '@/components/manage/services/BadgeCard'

export default function AlertCard({ alertUrl, lastText }: { alertUrl: string; lastText: string | null }) {
  let last = 'No alert has arrived yet.'
  if (lastText) {
    last = 'The last alert arrived ' + lastText + '.'
  }
  const zabbix = '{"status": "{EVENT.STATUS}", "message": "{EVENT.NAME}"}'
  const test = 'curl -fsS -X POST -H "Content-Type: application/json" -d \'{"status": "down", "message": "Test alert"}\' ' + alertUrl

  return (
    <section className="manage-panel badge-card">
      <h2>Alert URL</h2>
      <p className="card-status">
        Send alerts to this URL. The service is down while an alert fires and up once it is resolved. {last} Anyone with the URL can
        send alerts, so keep it private.
      </p>
      <div className="copy-fields">
        <CopyField label="Alert URL" value={alertUrl} />
        <CopyField label="Zabbix message body" value={zabbix} />
        <CopyField label="Test with curl" value={test} />
      </div>
      <p className="field-hint">
        Grafana - add a Webhook contact point with this URL. Alertmanager - add a webhook_configs receiver with this URL and keep
        send_resolved on. Zabbix - add a Webhook media type that sends the body above as a POST. Other tools can send JSON with a
        status like down or up and a message.
      </p>
    </section>
  )
}
