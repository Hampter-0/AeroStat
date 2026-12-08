import type { ReactNode } from 'react'

export default function Panel({
  title,
  intro,
  danger,
  className,
  children,
}: {
  title?: ReactNode
  intro?: ReactNode
  danger?: boolean
  className?: string
  children: ReactNode
}) {
  let classes = 'manage-panel'
  if (danger) {
    classes = classes + ' danger'
  }
  if (className) {
    classes = classes + ' ' + className
  }

  return (
    <section className={classes}>
      {title && <h2>{title}</h2>}
      {intro && <p className="panel-intro">{intro}</p>}
      {children}
    </section>
  )
}
