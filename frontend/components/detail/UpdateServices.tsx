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
  const [peek, setPeek] = useState(false)
  const [up, setUp] = useState(false)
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

  function pickSide() {
    const wrap = wrapRef.current
    if (!wrap) {
      return
    }
    const box = wrap.getBoundingClientRect()
    const needed = 64 + services.length * 34
    const below = window.innerHeight - box.bottom
    setUp(below < needed && box.top > below)
  }

  // The side is picked in the same render that shows the list, so it never
  // opens on one side and jumps to the other.
  function show() {
    pickSide()
    setPeek(true)
  }

  function hide() {
    setPeek(false)
  }

  function onPointerEnter(event: React.PointerEvent) {
    if (event.pointerType === 'mouse') {
      show()
    }
  }

  function onFocus(event: React.FocusEvent) {
    if (event.currentTarget.matches(':focus-visible')) {
      show()
    }
  }

  function toggle() {
    if (window.matchMedia('(hover: hover)').matches) {
      return
    }
    pickSide()
    setOpen(!open)
  }

  let className = 'update-services'
  if (open) {
    className = className + ' open'
  }
  if (up) {
    className = className + ' up'
  }

  return (
    <div className={className} ref={wrapRef}>
      <button type="button" className="update-services-button" aria-label="Affected services at this update" aria-expanded={open || peek} onClick={toggle} onPointerEnter={onPointerEnter} onPointerLeave={hide} onFocus={onFocus} onBlur={hide}>
        <Info />
      </button>
      {(open || peek) && (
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
      )}
    </div>
  )
}
