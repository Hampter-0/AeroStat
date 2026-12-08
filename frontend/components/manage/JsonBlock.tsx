import type { ReactNode } from 'react'

const TOKEN = /("(?:\\.|[^"\\])*")(\s*:)?|\b(true|false|null)\b|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)/g

function highlight(json: string): ReactNode[] {
  const nodes: ReactNode[] = []
  let last = 0
  for (const match of json.matchAll(TOKEN)) {
    const index = match.index || 0
    if (index > last) {
      nodes.push(json.slice(last, index))
    }
    if (match[1] && match[2]) {
      nodes.push(
        <span className="json-key" key={index}>
          {match[1]}
        </span>,
      )
      nodes.push(match[2])
    } else if (match[1]) {
      nodes.push(
        <span className="json-string" key={index}>
          {match[1]}
        </span>,
      )
    } else if (match[3] === 'null') {
      nodes.push(
        <span className="json-null" key={index}>
          {match[3]}
        </span>,
      )
    } else if (match[3]) {
      nodes.push(
        <span className="json-boolean" key={index}>
          {match[3]}
        </span>,
      )
    } else {
      nodes.push(
        <span className="json-number" key={index}>
          {match[4]}
        </span>,
      )
    }
    last = index + match[0].length
  }
  if (last < json.length) {
    nodes.push(json.slice(last))
  }
  return nodes
}

export default function JsonBlock({ value }: { value: unknown }) {
  return <pre className="json-view">{highlight(JSON.stringify(value, null, 2))}</pre>
}
