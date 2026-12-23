'use client'

import { useState } from 'react'
import { createPortal } from 'react-dom'
import SubscribeButton from '@/components/status/SubscribeButton'

const PLACEHOLDER = /\{\{\s*subscribe_button\s*\}\}/g

export default function CustomHeader({ html, subscribe }: { html: string; subscribe: boolean }) {
  const [root, setRoot] = useState<HTMLDivElement | null>(null)

  let filled = html.replace(PLACEHOLDER, '')
  if (subscribe) {
    filled = html.replace(PLACEHOLDER, '<span class="custom-header-subscribe" data-aerostatus-subscribe></span>')
  }

  const targets: Element[] = []
  if (root && subscribe) {
    for (const target of root.querySelectorAll('[data-aerostatus-subscribe]')) {
      targets.push(target)
    }
  }

  return (
    <>
      <div id="custom-header" className="custom-header-replaced" ref={setRoot} dangerouslySetInnerHTML={{ __html: filled }} />
      {targets.map(function (target, index) {
        return createPortal(<SubscribeButton />, target, 'subscribe-' + index)
      })}
    </>
  )
}
