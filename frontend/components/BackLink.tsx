import { PageLink } from '@/components/PageBase'

export default function BackLink({ href, label }: { href: string; label: string }) {
  return (
    <PageLink href={href} className="back-button">
      <span className="back-button-icon" aria-hidden="true">
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none">
          <path d="M16 10H5M9 6l-4 4 4 4" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
      {label}
    </PageLink>
  )
}
