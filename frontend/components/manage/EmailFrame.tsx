'use client'

export default function EmailFrame({ html, title, className }: { html: string; title: string; className?: string }) {
  function click(event: MouseEvent) {
    const target = event.target as Element | null
    if (!target || typeof target.closest !== 'function') {
      return
    }
    const link = target.closest('a')
    if (!link) {
      return
    }
    event.preventDefault()
    const href = link.getAttribute('href') || ''
    if (href === '' || href.startsWith('#')) {
      return
    }
    window.open(link.href, '_blank', 'noopener')
  }

  function load(event: React.SyntheticEvent<HTMLIFrameElement>) {
    const doc = event.currentTarget.contentDocument
    if (doc) {
      doc.addEventListener('click', click)
      doc.documentElement.style.overscrollBehavior = 'contain'
    }
  }

  return <iframe className={className} sandbox="allow-same-origin" srcDoc={html} title={title} onLoad={load} />
}
