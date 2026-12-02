'use client'

import { useEffect, useImperativeHandle, useRef, type Ref } from 'react'
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands'
import { css } from '@codemirror/lang-css'
import { html } from '@codemirror/lang-html'
import { javascript } from '@codemirror/lang-javascript'
import { markdown } from '@codemirror/lang-markdown'
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import { EditorState, type Extension } from '@codemirror/state'
import { EditorView, keymap, placeholder as placeholderText } from '@codemirror/view'
import { tags } from '@lezer/highlight'

export type CodeLanguage = 'html' | 'css' | 'javascript' | 'markdown'

export interface CodeEditorHandle {
  insert: (text: string) => void
  focus: () => void
}

const HIGHLIGHT = HighlightStyle.define([
  { tag: [tags.tagName, tags.angleBracket], color: 'var(--code-tag)' },
  { tag: tags.attributeName, color: 'var(--code-attribute)' },
  { tag: [tags.attributeValue, tags.string], color: 'var(--code-string)' },
  { tag: [tags.comment, tags.meta], color: 'var(--code-comment)', fontStyle: 'italic' },
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier], color: 'var(--code-keyword)' },
  { tag: [tags.propertyName, tags.className], color: 'var(--code-property)' },
  { tag: [tags.number, tags.unit, tags.bool, tags.atom], color: 'var(--code-number)' },
  { tag: [tags.url, tags.link], color: 'var(--code-link)', textDecoration: 'underline' },
  { tag: [tags.heading], color: 'var(--code-tag)', fontWeight: '700' },
  { tag: [tags.emphasis], fontStyle: 'italic' },
  { tag: [tags.strong], fontWeight: '700' },
  { tag: [tags.function(tags.variableName), tags.labelName], color: 'var(--code-function)' },
])

const LOOK = EditorView.theme({
  '&': {
    border: '1px solid var(--border)',
    borderRadius: '8px',
    color: 'var(--text)',
    background: 'var(--field)',
    fontSize: '13px',
  },
  '&.cm-focused': {
    outline: '2px solid var(--accent-bg)',
    borderColor: 'var(--link)',
  },
  '.cm-scroller': {
    fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
    lineHeight: '1.55',
  },
  '.cm-content': {
    padding: '12px 4px',
    caretColor: 'var(--text)',
  },
  '.cm-cursor': {
    borderLeftColor: 'var(--text)',
  },
  '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': {
    background: 'var(--accent-bg) !important',
  },
  '.cm-placeholder': {
    color: 'var(--subtle)',
  },
})

function language(name: CodeLanguage): Extension {
  if (name === 'css') {
    return css()
  }
  if (name === 'javascript') {
    return javascript()
  }
  if (name === 'markdown') {
    return markdown()
  }
  return html()
}

export default function CodeEditor({
  value,
  onChange,
  language: languageName,
  name,
  label,
  placeholder,
  minHeight,
  onFocus,
  editorRef,
}: {
  value: string
  onChange: (value: string) => void
  language: CodeLanguage
  name?: string
  label: string
  placeholder?: string
  minHeight?: number
  onFocus?: () => void
  editorRef?: Ref<CodeEditorHandle>
}) {
  const hostRef = useRef<HTMLDivElement>(null)
  const viewRef = useRef<EditorView | null>(null)
  const changeRef = useRef(onChange)
  const focusRef = useRef(onFocus)
  const startRef = useRef({ value: value, label: label, placeholder: placeholder || '', minHeight: minHeight || 160 })

  useEffect(
    function () {
      changeRef.current = onChange
      focusRef.current = onFocus
    },
    [onChange, onFocus],
  )

  useEffect(
    function () {
      if (!hostRef.current) {
        return
      }
      const start = startRef.current
      const view = new EditorView({
        parent: hostRef.current,
        state: EditorState.create({
          doc: start.value,
          extensions: [
            history(),
            keymap.of([...defaultKeymap, ...historyKeymap]),
            language(languageName),
            syntaxHighlighting(HIGHLIGHT),
            LOOK,
            EditorView.lineWrapping,
            EditorView.contentAttributes.of({ 'aria-label': start.label }),
            EditorView.theme({ '.cm-content, .cm-gutter': { minHeight: start.minHeight + 'px' } }),
            placeholderText(start.placeholder),
            EditorView.updateListener.of(function (update) {
              if (update.docChanged) {
                changeRef.current(update.state.doc.toString())
              }
              if (update.focusChanged && update.view.hasFocus && focusRef.current) {
                focusRef.current()
              }
            }),
          ],
        }),
      })
      viewRef.current = view
      return function () {
        view.destroy()
        viewRef.current = null
      }
    },
    [languageName],
  )

  useEffect(
    function () {
      const view = viewRef.current
      if (view && view.state.doc.toString() !== value) {
        view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
      }
    },
    [value],
  )

  useImperativeHandle(editorRef, function () {
    return {
      insert: function (text: string) {
        const view = viewRef.current
        if (!view) {
          return
        }
        const at = view.state.selection.main.head
        view.dispatch({ changes: { from: at, insert: text }, selection: { anchor: at + text.length } })
        view.focus()
      },
      focus: function () {
        if (viewRef.current) {
          viewRef.current.focus()
        }
      },
    }
  })

  return (
    <div className="code-editor">
      <div ref={hostRef} />
      {name && <input type="hidden" name={name} value={value} />}
    </div>
  )
}
