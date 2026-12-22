'use client'

import { usePathname } from 'next/navigation'
import { useEffect, useRef, useState } from 'react'
import { Menu, X } from '@/components/icons'
import Logo from './Logo'
import ThemeSwitcher from './ThemeSwitcher'
import SubscribeButton from '@/components/status/SubscribeButton'
import { PageLink, usePageBase } from '@/components/PageBase'

const links = [
  { href: '/', label: 'Status' },
  { href: '/incidents', label: 'Incidents' },
  { href: '/maintenance', label: 'Maintenance' },
]

export default function SiteHeader({
  siteName,
  contactUrl,
  companyUrl,
  subscribe,
}: {
  siteName: string
  contactUrl: string | null
  companyUrl: string | null
  subscribe: boolean
}) {
  const base = usePageBase()
  let pathname = usePathname()
  if (base !== '' && (pathname === base || pathname.startsWith(base + '/'))) {
    pathname = pathname.slice(base.length) || '/'
  }
  const [menuOpen, setMenuOpen] = useState(false)
  const menuRef = useRef<HTMLDivElement>(null)
  const innerRef = useRef<HTMLDivElement>(null)
  const actionsRef = useRef<HTMLDivElement>(null)
  const fullWidth = useRef(0)
  const [compact, setCompact] = useState(false)

  useEffect(
    function () {
      const inner = innerRef.current
      const actions = actionsRef.current
      if (!inner || !actions) {
        return
      }
      function measure() {
        if (!inner || !actions) {
          return
        }
        const name = inner.querySelector('.status-nav-brand span')
        const brand = inner.querySelector('.status-nav-brand')
        if (!compact && name && brand) {
          const brandWidth = brand.getBoundingClientRect().width - name.clientWidth + name.scrollWidth
          fullWidth.current = brandWidth + actions.getBoundingClientRect().width + 16
        }
        setCompact(inner.clientWidth < fullWidth.current)
      }
      const observer = new ResizeObserver(measure)
      observer.observe(inner)
      return function () {
        observer.disconnect()
      }
    },
    [compact]
  )

  useEffect(
    function () {
      if (!menuOpen) {
        return
      }
      function onPointerDown(event: PointerEvent) {
        if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
          setMenuOpen(false)
        }
      }
      function onKeyDown(event: KeyboardEvent) {
        if (event.key === 'Escape') {
          setMenuOpen(false)
        }
      }
      document.addEventListener('pointerdown', onPointerDown)
      document.addEventListener('keydown', onKeyDown)
      return function () {
        document.removeEventListener('pointerdown', onPointerDown)
        document.removeEventListener('keydown', onKeyDown)
      }
    },
    [menuOpen]
  )

  function navClass(path: string) {
    if (pathname === path) {
      return 'active'
    }
    if (path !== '/' && pathname.startsWith(path + '/')) {
      return 'active'
    }
    if (path === '/incidents' && pathname === '/uptime') {
      return 'active'
    }
    return ''
  }

  function closeMenu() {
    setMenuOpen(false)
  }

  let menuIcon = <Menu />
  if (menuOpen) {
    menuIcon = <X size={18} />
  }

  function toggleMenu() {
    setMenuOpen(!menuOpen)
  }

  let menuLabel = 'Open menu'
  if (menuOpen) {
    menuLabel = 'Close menu'
  }

  let brand = (
    <PageLink href="/" className="status-nav-brand">
      <Logo />
      <span>{siteName}</span>
    </PageLink>
  )
  if (companyUrl) {
    brand = (
      <a href={companyUrl} className="status-nav-brand" target="_blank" rel="noopener noreferrer">
        <Logo />
        <span>{siteName}</span>
      </a>
    )
  }

  let innerClass = 'status-nav-inner'
  if (compact) {
    innerClass = 'status-nav-inner compact'
  }

  return (
    <header className="status-nav">
      <div className={innerClass} ref={innerRef}>
        {brand}
        <div className="status-nav-actions" ref={actionsRef}>
          <nav className="status-nav-right" aria-label="Status navigation">
            {links.map(function (link) {
              return (
                <PageLink href={link.href} className={navClass(link.href)} key={link.href}>
                  {link.label}
                </PageLink>
              )
            })}
            {contactUrl && <a href={contactUrl} target="_blank">Contact</a>}
          </nav>
          <div className="dropdown mobile-menu" ref={menuRef}>
            <button
              type="button"
              className="dropdown-trigger"
              aria-haspopup="menu"
              aria-expanded={menuOpen}
              aria-label={menuLabel}
              onClick={toggleMenu}
            >
              {menuIcon}
            </button>
            {menuOpen && (
              <nav className="dropdown-menu" aria-label="Status navigation">
                {links.map(function (link) {
                  return (
                    <PageLink href={link.href} className={navClass(link.href)} key={link.href} onClick={closeMenu}>
                      {link.label}
                    </PageLink>
                  )
                })}
                {contactUrl && <a href={contactUrl} target="_blank">Contact</a>}
              </nav>
            )}
          </div>
          <ThemeSwitcher />
          {subscribe && <SubscribeButton />}
        </div>
      </div>
    </header>
  )
}
