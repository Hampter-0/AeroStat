'use client'

import { X } from '@/components/icons'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import type { ManageGroup } from '@/lib/services'
import { plural } from '@/lib/format'

export default function BulkBar({
  count,
  groups,
  canEdit,
  canDelete,
  busy,
  onAction,
  onClear,
}: {
  count: number
  groups: ManageGroup[]
  canEdit: boolean
  canDelete: boolean
  busy: boolean
  onAction: (action: string, groupId: string | null) => void
  onClear: () => void
}) {
  const confirm = useConfirm()

  const countText = plural(count, 'service') + ' selected'

  function moveTo(event: React.ChangeEvent<HTMLSelectElement>) {
    const value = event.target.value
    event.target.value = ''
    if (value === '') {
      return
    }
    let groupId: string | null = value
    if (value === 'other') {
      groupId = null
    }
    onAction('move', groupId)
  }

  function pause() {
    onAction('pause', null)
  }

  function resume() {
    onAction('resume', null)
  }

  function remove() {
    confirm({
      title: 'Delete ' + plural(count, 'service') + '?',
      message: 'Their check history goes too. Incidents and maintenance that mention them are kept. This cannot be undone.',
      confirmText: 'Delete',
      danger: true,
    }).then(function (answer) {
      if (answer) {
        onAction('delete', null)
      }
    })
  }

  return (
    <div className="bulk-bar" role="region" aria-label="Selected services">
      <span className="bulk-count">{countText}</span>
      <div className="bulk-actions">
        {canEdit && (
          <select className="bulk-select" defaultValue="" onChange={moveTo} disabled={busy} aria-label="Move to group">
            <option value="">Move to…</option>
            {groups.map(function (group) {
              return (
                <option value={group.id} key={group.id}>
                  {group.name}
                </option>
              )
            })}
            <option value="other">Other</option>
          </select>
        )}
        {canEdit && (
          <button type="button" className="button-secondary" onClick={pause} disabled={busy}>
            Pause
          </button>
        )}
        {canEdit && (
          <button type="button" className="button-secondary" onClick={resume} disabled={busy}>
            Resume
          </button>
        )}
        {canDelete && (
          <button type="button" className="button-danger" onClick={remove} disabled={busy}>
            Delete
          </button>
        )}
        <button type="button" className="icon-button" onClick={onClear} aria-label="Clear selection" title="Clear selection">
          <X />
        </button>
      </div>
    </div>
  )
}
