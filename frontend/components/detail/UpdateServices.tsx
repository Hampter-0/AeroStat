'use client'

import { useEffect, useRef, useState } from 'react'
import { Info } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'

export default function UpdateServices({
  services,
  tone,
  kind,
}: {
  services: string[]
  tone: string
  kind: GlyphKind
}) {
  const [open, setOpen] = useState(false)
  const wrapRef = useRef<HTMLDivElement>(null)

  useEffect(
    function () {
      if (!open) {
        return
      }
      function onClick(event: MouseEvent) {
        if (wrapRef.current && !wrapRef.current.contains(event.target as Node)) {
          setOpen(false)
        }
      }
      function onKey(event: KeyboardEvent) {
        if (event.key === 'Escape') {
          setOpen(false)
        }
      }
      document.addEventListener('mousedown', onClick)
      document.addEventListener('keydown', onKey)
      return function () {
        document.removeEventListener('mousedown', onClick)
        document.removeEventListener('keydown', onKey)
      }
    },
    [open],
  )

  function toggle() {
    if (window.matchMedia('(hover: hover)').matches) {
      return
    }
    setOpen(!open)
  }

  let className = 'update-services'
  if (open) {
    className = 'update-services open'
  }

  return (
    <div className={className} ref={wrapRef}>
      <button type="button" className="update-services-button" aria-label="Affected services at this update" aria-expanded={open} onClick={toggle}>
        <Info />
      </button>
      <div className="update-services-popover" role="tooltip">
        <span className="update-services-title">Affected services</span>
        <ul>
          {services.map(function (name) {
            return (
              <li key={name}>
                <span className={'tone-' + tone}>
                  <StatusGlyph kind={kind} size={18} />
                </span>
                {name}
              </li>
            )
          })}
        </ul>
      </div>
    </div>
  )
}
