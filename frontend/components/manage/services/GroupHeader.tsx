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
  showOnPage,
  openByDefault,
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
  showOnPage: boolean
  openByDefault: boolean
  serviceCount: number
  isFirst: boolean
  isLast: boolean
  canEdit: boolean
  canDelete: boolean
}) {
  const [editing, setEditing] = useState(false)
  const [together, setTogether] = useState(notifyTogether)
  const [renameState, renameAction, renaming] = useActionState(renameGroup, initialState)
  useResultToast(renameState)
  const { formRef: renameFormRef, onSubmit: renameSubmit } = useFormSubmit(renameAction, renameState)
  const [seenState, setSeenState] = useState(renameState)
  if (renameState !== seenState) {
    setSeenState(renameState)
    if (renameState.success) {
      setEditing(false)
    }
  }
  const [deleteState, deleteAction, deleting] = useActionState(deleteGroup, initialState)
  useResultToast(deleteState)

  function startEditing() {
    setTogether(notifyTogether)
    setEditing(true)
  }

  function stopEditing() {
    setEditing(false)
  }

  function changeTogether(event: React.ChangeEvent<HTMLInputElement>) {
    setTogether(event.target.checked)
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
          {!showOnPage && <span className="group-notify-badge">Hidden from status page</span>}
        </h2>
      )}
      {editing && (
        <form ref={renameFormRef} action={renameAction} onSubmit={renameSubmit} className="group-edit-form manage-form">
          <input type="hidden" name="id" value={id} />
          <div className="form-row">
            <label>
              <span>Group name</span>
              <input name="name" defaultValue={name} required maxLength={100} autoFocus />
            </label>
            {together && (
              <label>
                <span>Resend every</span>
                <div className="interval-field">
                  <input
                    type="number"
                    name="resend_minutes"
                    min={1}
                    max={1440}
                    defaultValue={resendValue}
                    placeholder="Never"
                    aria-label="Resend every, in minutes"
                  />
                  <span className="interval-suffix">minutes</span>
                </div>
                <small className="field-hint">Repeats the down message while the group stays down. Empty sends it once.</small>
              </label>
            )}
          </div>
          <label className="check-row hint-row">
            <input type="checkbox" name="notify_together" checked={together} onChange={changeTogether} />
            <span>
              <strong>Notify for the whole group</strong>
              <small>
                One message when a service in this group goes down and one when they all work again, instead of a
                message per service.
              </small>
            </span>
          </label>
          <label className="check-row hint-row">
            <input type="checkbox" name="show_on_page" defaultChecked={showOnPage} />
            <span>
              <strong>Show on status page</strong>
              <small>When off, its services are still checked, but visitors and subscribers don’t see the group.</small>
            </span>
          </label>
          <label className="check-row hint-row">
            <input type="checkbox" name="open_by_default" defaultChecked={openByDefault} />
            <span>
              <strong>Open on the status page</strong>
              <small>Visitors see its services right away. When off, they click the group to see them.</small>
            </span>
          </label>
          <div className="group-edit-actions">
            <button type="button" className="button-secondary" onClick={stopEditing}>
              Cancel
            </button>
            <button type="submit" className="button-primary" disabled={renaming}>
              Save
            </button>
          </div>
        </form>
      )}
      {!editing && (canEdit || canDelete) && (
        <div className="group-header-actions">
          {canEdit && (
            <button type="button" className="link-button" onClick={startEditing}>
              Edit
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
