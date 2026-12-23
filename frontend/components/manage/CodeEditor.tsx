'use client'

import dynamic from 'next/dynamic'
import type { Ref } from 'react'

export type CodeLanguage = 'html' | 'css' | 'javascript' | 'markdown'

export interface CodeEditorHandle {
  insert: (text: string) => void
  focus: () => void
}

export interface CodeEditorProps {
  value: string
  onChange: (value: string) => void
  language: CodeLanguage
  label: string
  placeholder?: string
  minHeight?: number
  onFocus?: () => void
  editorRef?: Ref<CodeEditorHandle>
}

const DEFAULT_HEIGHT = 160

const CodeEditorView = dynamic(
  function () {
    return import('./CodeEditorView')
  },
  { ssr: false },
)

/** A code field for a form. With a `name` it is also sent when the editor has not loaded yet. */
export default function CodeEditor({ name, ...props }: CodeEditorProps & { name?: string }) {
  const minHeight = props.minHeight || DEFAULT_HEIGHT
  return (
    <div className="code-editor" style={{ minHeight: minHeight }}>
      <CodeEditorView {...props} minHeight={minHeight} />
      {name && <input type="hidden" name={name} value={props.value} />}
    </div>
  )
}
