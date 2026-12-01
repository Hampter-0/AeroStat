'use client'

import { useActionState, useState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { deleteGroup, moveGroup, renameGroup } from '@/app/manage/(panel)/services/actions'
import MoveButtons from './MoveButtons'
import { useConfirmedSubmit } from '@/components/manage/confirm/Confirm'
import { useFormSubmit } from '@/lib/use-form-submit'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function GroupHeader({
  id,
  name,
  notifyTogether,
  resendMinutes,
  serviceCount,
  isFirst,
  isLast,
  canEdit,
  canDelete,
}: {
  id: string
  name: string
  notifyTogether: boolean
  resendMinutes: number | null
  serviceCount: number
  isFirst: boolean
  isLast: boolean
  canEdit: boolean
  canDelete: boolean
}) {
  const [editing, setEditing] = useState(false)
  const [renameState, renameAction, renaming] = useActionState(renameGroup, initialState)
  useResultToast(renameState)
  const { formRef: renameFormRef, onSubmit: renameSubmit } = useFormSubmit(renameAction, renameState)
  const [deleteState, deleteAction, deleting] = useActionState(deleteGroup, initialState)
  useResultToast(deleteState)

  function toggleEditing() {
    setEditing(!editing)
  }

  let deleteMessage = 'This cannot be undone.'
  if (serviceCount > 0) {
    deleteMessage = 'Its ' + serviceCount + ' service(s) are kept and move to "Other".'
  }
  const confirmDelete = useConfirmedSubmit(deleteAction, {
    title: 'Delete the group "' + name + '"?',
    message: deleteMessage,
    confirmText: 'Delete group',
    danger: true,
  })

  let renameLabel = 'Edit'
  if (editing) {
    renameLabel = 'Cancel'
  }

  let resendValue = ''
  if (resendMinutes !== null) {
    resendValue = String(resendMinutes)
  }

  return (
    <div className="group-header">
      {!editing && (
        <h2>
          {name}
          {notifyTogether && <span className="group-notify-badge">Notifies as a group</span>}
        </h2>
      )}
      {editing && (
        <form ref={renameFormRef} action={renameAction} onSubmit={renameSubmit} className="group-edit-form manage-form">
          <input type="hidden" name="id" value={id} />
          <div className="inline-form">
            <input name="name" defaultValue={name} required maxLength={100} aria-label="Group name" autoFocus />
            <button type="submit" className="button-primary" disabled={renaming}>
              Save
            </button>
          </div>
          <label className="check-row hint-row">
            <input type="checkbox" name="notify_together" defaultChecked={notifyTogether} />
            <span>
              <strong>Notify for the whole group</strong>
              <small>
                One message when a service in this group goes down and one when they all work again, instead of a
                message per service.
              </small>
            </span>
          </label>
          <label className="group-resend">
            <span>Resend every (minutes)</span>
            <input
              type="number"
              name="resend_minutes"
              min={1}
              max={1440}
              defaultValue={resendValue}
              placeholder="Never"
            />
            <small>Repeats the down message while the group stays down. Leave empty for once.</small>
          </label>
        </form>
      )}
      {(canEdit || canDelete) && (
        <div className="group-header-actions">
          {canEdit && (
            <button type="button" className="link-button" onClick={toggleEditing}>
              {renameLabel}
            </button>
          )}
          {canDelete && (
            <form action={deleteAction} onSubmit={confirmDelete}>
              <input type="hidden" name="id" value={id} />
              <button type="submit" className="link-button danger" disabled={deleting}>
                Delete
              </button>
            </form>
          )}
          {canEdit && <MoveButtons id={id} label={name} isFirst={isFirst} isLast={isLast} action={moveGroup} />}
        </div>
      )}
    </div>
  )
}
