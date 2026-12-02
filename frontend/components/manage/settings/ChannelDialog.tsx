'use client'

import type { ReactNode, Ref } from 'react'
import { X } from '@/components/icons'

export default function ChannelDialog({
  dialogRef,
  title,
  intro,
  onClose,
  saveText,
  pending,
  children,
}: {
  dialogRef: Ref<HTMLDialogElement>
  title: string
  intro: string
  onClose: () => void
  saveText: string
  pending: boolean
  children: ReactNode
}) {
  return (
    <dialog ref={dialogRef} className="activity-dialog integration-dialog" aria-label={title}>
      <div className="activity-dialog-head">
        <div>
          <h2>{title}</h2>
          <p>{intro}</p>
        </div>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close">
          <X />
        </button>
      </div>
      <div className="integration-dialog-body">
        {children}
        <div className="form-actions">
          <button type="submit" className="button-primary" disabled={pending}>
            {saveText}
          </button>
        </div>
      </div>
    </dialog>
  )
}
