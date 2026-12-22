'use client'

import { useEffect } from 'react'

const FIELDS = 'input, select, textarea, button[type="submit"], button:not([type])'

/**
 * Switches off every form on the page while an admin views the panel as
 * someone else. Search keeps working, and the backend refuses changes anyway.
 */
export default function ReadOnlyForms() {
  useEffect(function () {
    const content = document.querySelector('.manage-content')
    if (!content) {
      return
    }
    function lock() {
      for (const form of content!.querySelectorAll('form:not([role="search"]):not([method="get"])')) {
        for (const field of form.querySelectorAll<HTMLInputElement>(FIELDS)) {
          if (!field.disabled) {
            field.disabled = true
          }
        }
      }
    }
    lock()
    // Pages and dialogs that open later bring their own forms.
    const observer = new MutationObserver(lock)
    observer.observe(content, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled'] })
    return function () {
      observer.disconnect()
    }
  }, [])
  return null
}
