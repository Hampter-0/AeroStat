'use client'

import { useEffect, useRef, useState, useTransition } from 'react'
import { previewTemplate, saveTemplate, testTemplate } from '@/app/manage/(panel)/settings/actions'
import { useToast } from '@/components/manage/toast/Toasts'
import CodeEditor, { type CodeEditorHandle } from '@/components/manage/CodeEditor'
import type { NotificationTemplate } from '@/lib/notifications'
import EmailFrame from '@/components/manage/EmailFrame'
import { useUnsavedGuard } from '@/lib/use-unsaved-guard'

type FieldName = 'title' | 'body' | 'emailSubject' | 'emailBody'


export default function TemplateEditor({ template }: { template: NotificationTemplate }) {
  const show = useToast()
  const [saved, setSaved] = useState(template)
  const [title, setTitle] = useState(template.title)
  const [body, setBody] = useState(template.body)
  const [emailSubject, setEmailSubject] = useState(template.email_subject)
  const [emailBody, setEmailBody] = useState(template.email_body)
  const [enabled, setEnabled] = useState(template.enabled)
  const [preview, setPreview] = useState({ title: '', body: '', emailSubject: '', emailHtml: '' })
  const [previewError, setPreviewError] = useState('')
  const [saving, startSaving] = useTransition()
  const [testing, startTesting] = useTransition()
  const titleRef = useRef<HTMLInputElement>(null)
  const bodyRef = useRef<HTMLTextAreaElement>(null)
  const emailSubjectRef = useRef<HTMLInputElement>(null)
  const codeRef = useRef<CodeEditorHandle>(null)
  const lastField = useRef<FieldName>('body')

  useEffect(
    function () {
      let stale = false
      const timer = setTimeout(async function () {
        const result = await previewTemplate(template.id, title, body, emailSubject, emailBody)
        if (stale) {
          return
        }
        if (result.error) {
          setPreviewError(result.error)
        } else {
          setPreviewError('')
          setPreview({ title: result.title, body: result.body, emailSubject: result.emailSubject, emailHtml: result.emailHtml })
        }
      }, 300)
      return function () {
        stale = true
        clearTimeout(timer)
      }
    },
    [template.id, title, body, emailSubject, emailBody],
  )

  function onTitle(event: React.ChangeEvent<HTMLInputElement>) {
    setTitle(event.target.value)
  }

  function onBody(event: React.ChangeEvent<HTMLTextAreaElement>) {
    setBody(event.target.value)
  }

  function onEmailSubject(event: React.ChangeEvent<HTMLInputElement>) {
    setEmailSubject(event.target.value)
  }

  function onEmailBody(next: string) {
    setEmailBody(next)
  }

  function onAccountBody(next: string) {
    setBody(next)
  }

  function onEnabled(event: React.ChangeEvent<HTMLInputElement>) {
    setEnabled(event.target.checked)
  }

  function focusTitle() {
    lastField.current = 'title'
  }

  function focusBody() {
    lastField.current = 'body'
  }

  function focusEmailSubject() {
    lastField.current = 'emailSubject'
  }

  function focusEmailBody() {
    lastField.current = 'emailBody'
  }

  function placeCursor(field: HTMLInputElement | HTMLTextAreaElement | null, at: number) {
    if (!field) {
      return
    }
    setTimeout(function () {
      field.focus()
      field.setSelectionRange(at, at)
    }, 0)
  }

  function insertInto(field: HTMLInputElement | HTMLTextAreaElement | null, current: string, set: (value: string) => void, text: string) {
    let at = current.length
    if (field && field.selectionStart !== null) {
      at = field.selectionStart
    }
    set(current.slice(0, at) + text + current.slice(at))
    placeCursor(field, at + text.length)
  }

  function insertCode(text: string) {
    if (codeRef.current) {
      codeRef.current.insert(text)
    }
  }

  function insert(name: string) {
    const text = '{{ ' + name + ' }}'
    if (lastField.current === 'title') {
      insertInto(titleRef.current, title, setTitle, text)
    } else if (lastField.current === 'emailSubject') {
      insertInto(emailSubjectRef.current, emailSubject, setEmailSubject, text)
    } else if (lastField.current === 'emailBody') {
      insertCode(text)
    } else {
      if (template.account) {
        insertCode(text)
      } else {
        insertInto(bodyRef.current, body, setBody, text)
      }
    }
  }

  function store(values: { title: string; body: string; emailSubject: string; emailBody: string; enabled: boolean }, message: string) {
    startSaving(async function () {
      const result = await saveTemplate(template.id, values.title, values.body, values.emailSubject, values.emailBody, values.enabled)
      if (result.error) {
        show(result.error, 'error')
        return
      }
      const next = {
        ...saved,
        title: values.title.trim(),
        body: values.body.trim(),
        email_subject: values.emailSubject.trim(),
        email_body: values.emailBody.trim(),
        enabled: values.enabled,
      }
      setSaved(next)
      setTitle(next.title)
      setBody(next.body)
      setEmailSubject(next.email_subject)
      setEmailBody(next.email_body)
      show(message, 'success')
    })
  }

  function save() {
    store({ title: title, body: body, emailSubject: emailSubject, emailBody: emailBody, enabled: enabled }, 'Saved')
  }

  function reset() {
    store(
      {
        title: template.default_title,
        body: template.default_body,
        emailSubject: template.default_email_subject,
        emailBody: template.default_email_body,
        enabled: enabled,
      },
      'Back to the built-in message',
    )
  }

  function sendTest() {
    startTesting(async function () {
      const result = await testTemplate(template.id, title, body, emailSubject, emailBody)
      if (result.error) {
        show(result.error, 'error')
      } else if (result.success) {
        show(result.success, 'success')
      }
    })
  }

  const changed =
    title.trim() !== saved.title ||
    body.trim() !== saved.body ||
    emailSubject.trim() !== saved.email_subject ||
    emailBody.trim() !== saved.email_body ||
    enabled !== saved.enabled

  useUnsavedGuard(changed)
  let custom =
    saved.title !== template.default_title ||
    saved.body !== template.default_body ||
    saved.email_subject !== template.default_email_subject ||
    saved.email_body !== template.default_email_body.trim()
  if (template.account) {
    custom = saved.title !== template.default_title || saved.body !== template.default_body
  }

  let saveText = 'Save'
  if (saving) {
    saveText = 'Saving…'
  }
  let testText = 'Send test'
  if (testing) {
    testText = 'Sending…'
  }

  let enabledHint = 'Turn it off to stop sending this message to every channel and by email.'
  if (template.account) {
    enabledHint = 'Turn it off to stop sending this email.'
  }
  if (!template.can_disable) {
    enabledHint = 'Always sent, because people need it to sign in.'
    if (template.id === 'subscribe_confirm') {
      enabledHint = 'Always sent, because visitors need it to sign up.'
    } else if (template.id === 'user_invite') {
      enabledHint = 'Always sent when email is set up, because the invite needs it.'
    }
  }

  const emailFrame = preview.emailHtml

  let emailSubjectText = preview.emailSubject
  if (!emailSubjectText) {
    emailSubjectText = preview.title
  }

  let emailIntro =
    'The subject and body of the email, in Markdown or HTML. Your logo goes at the top. The details, like the status and the affected services, and a button to the status page are added below your text.'
  if (template.account) {
    emailIntro = 'The subject and body of the email, in Markdown or HTML. Your logo goes at the top.'
    if (template.id === 'password_reset') {
      emailIntro = emailIntro + ' The button to choose a new password is added below your text.'
    } else if (template.id === 'user_invite') {
      emailIntro = emailIntro + ' The button to create the account and how long the link works are added below your text.'
    } else if (template.id === 'sign_in_code') {
      emailIntro = emailIntro + ' The code is shown big below your text.'
    } else if (template.id === 'subscribe_confirm') {
      emailIntro = emailIntro + ' The confirm button and how long the link works are added below your text.'
    } else if (template.id === 'subscribe_welcome') {
      emailIntro = emailIntro + ' A button to the status page and the Stop these emails link are added below your text.'
    }
  }

  let subjectField = (
    <input
      ref={emailSubjectRef}
      value={emailSubject}
      onChange={onEmailSubject}
      onFocus={focusEmailSubject}
      placeholder={title || template.default_title}
      maxLength={256}
    />
  )
  let bodyField = (
    <CodeEditor
      editorRef={codeRef}
      language="markdown"
      label="Email body"
      value={emailBody}
      onChange={onEmailBody}
      onFocus={focusEmailBody}
      placeholder={template.default_email_body}
      minHeight={240}
    />
  )
  if (template.account) {
    subjectField = <input ref={titleRef} value={title} onChange={onTitle} onFocus={focusTitle} placeholder={template.default_title} maxLength={256} />
    bodyField = (
      <CodeEditor
        editorRef={codeRef}
        language="markdown"
        label="Email body"
        value={body}
        onChange={onAccountBody}
        onFocus={focusBody}
        placeholder={template.default_body}
        minHeight={240}
      />
    )
  }

  return (
    <div className="templates-form">
      <section className="manage-panel">
        <div className="manage-form template-top">
          <label>
            <span>Key</span>
            <input value={template.id} readOnly />
          </label>
          <label className="check-row hint-row">
            <input type="checkbox" checked={enabled} onChange={onEnabled} disabled={!template.can_disable} />
            <span>
              <strong>Enabled</strong>
              <small>{enabledHint}</small>
            </span>
          </label>
        </div>
      </section>

      {!template.account && (
        <section className="manage-panel">
          <h2>Chat, push and webhook</h2>
          <p className="panel-intro">The title and text of the message in your channels. Leave a field empty to keep the built-in wording.</p>
          <div className="templates-grid">
            <div className="manage-form templates-fields">
              <label>
                <span>Title</span>
                <input ref={titleRef} value={title} onChange={onTitle} onFocus={focusTitle} placeholder={template.default_title} maxLength={256} />
              </label>
              <label>
                <span>Text</span>
                <textarea ref={bodyRef} value={body} onChange={onBody} onFocus={focusBody} placeholder={template.default_body} rows={6} maxLength={2000} />
              </label>
            </div>
            <div className="template-preview">
              <span className="template-vars-title">Preview with sample values</span>
              {previewError !== '' && <p className="template-preview-error">{previewError}</p>}
              {previewError === '' && (
                <div className="template-preview-card">
                  <strong>{preview.title}</strong>
                  <p>{preview.body}</p>
                  <span className="template-preview-note">The details, like the status and the affected services, are added here.</span>
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      <section className="manage-panel">
        <h2>Email</h2>
        <p className="panel-intro">{emailIntro}</p>
        <div className="templates-grid">
          <div className="manage-form templates-fields">
            <label>
              <span>Subject</span>
              {subjectField}
            </label>
            <label>
              <span>Body</span>
              {bodyField}
            </label>
          </div>
          <div className="template-preview">
            <span className="template-vars-title">Preview with sample values</span>
            {previewError !== '' && <p className="template-preview-error">{previewError}</p>}
            {previewError === '' && (
              <div className="template-email-preview">
                <span className="template-email-subject">{emailSubjectText}</span>
                {emailFrame !== '' && <EmailFrame html={emailFrame} title="Email preview" />}
              </div>
            )}
          </div>
        </div>
      </section>

      <section className="manage-panel">
        <h2>Values</h2>
        <p className="panel-intro">
          Click a value to add it where your cursor is. Reset to default brings back the built-in code. Templates use the Jinja syntax, so {'{% if severity == "Critical" %}…{% endif %}'} shows a part only
          sometimes.
        </p>
        <div className="template-var-list">
          {template.vars.map(function (item) {
            function add() {
              insert(item.name)
            }
            return (
              <button type="button" className="template-var" onClick={add} title={item.hint} key={item.name}>
                <code>{'{{ ' + item.name + ' }}'}</code>
                <small>{item.hint}</small>
              </button>
            )
          })}
        </div>
      </section>

      <div className="form-actions template-actions">
        {custom && (
          <button type="button" className="button-secondary" onClick={reset} disabled={saving}>
            Reset to default
          </button>
        )}
        <button type="button" className="button-secondary" onClick={sendTest} disabled={testing}>
          {testText}
        </button>
        <button type="button" className="button-primary" onClick={save} disabled={saving || !changed}>
          {saveText}
        </button>
      </div>
    </div>
  )
}
