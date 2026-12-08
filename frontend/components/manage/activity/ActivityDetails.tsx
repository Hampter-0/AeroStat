'use client'

import { useRef } from 'react'
import { X } from '@/components/icons'
import JsonBlock from '@/components/manage/JsonBlock'

export default function ActivityDetails({ details, summary }: { details: unknown; summary: string }) {
  const dialogRef = useRef<HTMLDialogElement>(null)

  function open() {
    if (dialogRef.current) {
      dialogRef.current.showModal()
    }
  }

  function close() {
    if (dialogRef.current) {
      dialogRef.current.close()
    }
  }

  function closeOnBackdrop(event: React.MouseEvent<HTMLDialogElement>) {
    if (event.target === dialogRef.current) {
      close()
    }
  }

  return (
    <>
      <button type="button" className="info-button" onClick={open} aria-label={'Details: ' + summary} title="Details">
        i
      </button>
      <dialog ref={dialogRef} className="activity-dialog" onClick={closeOnBackdrop} aria-label="Activity details">
        <div className="activity-dialog-head">
          <div>
            <h2>Activity details</h2>
            <p>{summary}</p>
          </div>
          <button type="button" className="icon-button" onClick={close} aria-label="Close">
            <X size={14} />
          </button>
        </div>
        <JsonBlock value={details} />
      </dialog>
    </>
  )
}
