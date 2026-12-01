import { Info } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'

export default function UpdateServices({
  services,
  tone,
  kind,
}: {
  services: string[]
  tone: string
  kind: GlyphKind
}) {
  return (
    <div className="update-services">
      <button type="button" className="update-services-button" aria-label="Affected services at this update">
        <Info />
      </button>
      <div className="update-services-popover" role="tooltip">
        <span className="update-services-title">Affected services</span>
        <ul>
          {services.map(function (name) {
            return (
              <li key={name}>
                <span className={'tone-' + tone}>
                  <StatusGlyph kind={kind} size={18} />
                </span>
                {name}
              </li>
            )
          })}
        </ul>
      </div>
    </div>
  )
}
