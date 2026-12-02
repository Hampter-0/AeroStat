import CodeThemes from '@/components/manage/settings/CodeThemes'
import type { CodeTheme } from '@/lib/code-themes'

export default function CodeTab({ themes }: { themes: CodeTheme[] }) {
  return (
      <section className="manage-panel activity-panel">
        <div className="activity-panel-head">
          <h2>Themes</h2>
          <p className="code-warning">
            Your own CSS, HTML and JavaScript, saved as themes you can turn on and off, for the status page, the panel or both. JavaScript runs for
            everyone who opens those pages, so only add code you trust. If a theme breaks the panel, open /manage/safe to turn code themes off there
            for your browser.
          </p>
        </div>
        <CodeThemes themes={themes} />
      </section>
  )
}
