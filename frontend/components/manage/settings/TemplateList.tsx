'use client'

import Link from 'next/link'
import { Check, X } from '@/components/icons'
import DataTable from '@/components/manage/DataTable'
import StateBadge from '@/components/StateBadge'
import type { NotificationTemplate } from '@/lib/notifications'

const COLUMNS = [{ label: 'Message' }, { label: 'Subject' }, { label: 'Sent to' }, { label: 'Enabled' }, { label: 'Edit', hidden: true }]

function subject(template: NotificationTemplate): string {
  if (template.account) {
    return template.title
  }
  return template.email_subject
}

function searchText(template: NotificationTemplate): string {
  return template.label + ' ' + subject(template) + ' ' + template.id
}

function Row({ template }: { template: NotificationTemplate }) {
  let sentTo = 'Channels and email'
  if (template.id.startsWith('subscribe_')) {
    sentTo = 'Email to the subscriber'
  } else if (template.id === 'user_invite') {
    sentTo = 'Email to the invited person'
  } else if (template.account) {
    sentTo = 'Email to the user'
  }
  let custom = null
  if (template.custom) {
    custom = <StateBadge tone="blue">Custom</StateBadge>
  }
  let enabled = (
    <span className="template-enabled on" aria-label="Enabled">
      <Check size={16} />
    </span>
  )
  if (!template.enabled) {
    enabled = (
      <span className="template-enabled off" aria-label="Turned off">
        <X size={16} />
      </span>
    )
  }
  return (
    <tr>
      <td>
        <span className="template-name">
          <strong>{template.label}</strong>
          {custom}
        </span>
      </td>
      <td className="table-muted template-subject">{subject(template)}</td>
      <td className="table-muted">{sentTo}</td>
      <td>{enabled}</td>
      <td className="table-action">
        <Link href={'/manage/settings/templates/' + template.id} className="button-secondary">
          Edit
        </Link>
      </td>
    </tr>
  )
}

export default function TemplateList({ templates }: { templates: NotificationTemplate[] }) {
  function rows(items: NotificationTemplate[]) {
    return items.map(function (template) {
      return <Row template={template} key={template.id} />
    })
  }

  return (
    <DataTable
      items={templates}
      columns={COLUMNS}
      rows={rows}
      searchText={searchText}
      noun="template"
      nounPlural="templates"
      emptyText="No templates."
      className="templates-table"
    />
  )
}
