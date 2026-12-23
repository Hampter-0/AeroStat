function normalize(ip: string): string {
  let value = ip.trim()
  if (value.startsWith('::ffff:')) {
    value = value.slice(7)
  }
  return value
}

function isPrivate(ip: string): boolean {
  const value = normalize(ip).toLowerCase()
  if (value === '::1' || value.startsWith('fc') || value.startsWith('fd') || value.startsWith('fe80:')) {
    return true
  }
  const parts = value.split('.').map(Number)
  if (parts.length !== 4 || parts.some(Number.isNaN)) {
    return false
  }
  const [a, b] = parts
  if (a === 127 || a === 10) {
    return true
  }
  if (a === 172 && b >= 16 && b <= 31) {
    return true
  }
  if (a === 192 && b === 168) {
    return true
  }
  if (a === 169 && b === 254) {
    return true
  }
  return false
}

function peerAddress(peer: string | null): string | null {
  const token = process.env.AEROSTATUS_PEER_TOKEN
  if (!peer || !token) {
    return null
  }
  const prefix = token + '|'
  if (!peer.startsWith(prefix)) {
    return null
  }
  const address = normalize(peer.slice(prefix.length))
  if (address === '') {
    return null
  }
  return address
}

const PROXY_CACHE_MS = 30000

let proxyCache: { at: number; ranges: Range[] } = { at: 0, ranges: [] }

interface Range {
  value: bigint
  bits: number
  size: number
}

function parseV4(text: string): bigint | null {
  const parts = text.split('.')
  if (parts.length !== 4) {
    return null
  }
  let value = BigInt(0)
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part) || Number(part) > 255) {
      return null
    }
    value = value * BigInt(256) + BigInt(Number(part))
  }
  return value
}

function parseV6(text: string): bigint | null {
  let value = text.toLowerCase()
  const zone = value.indexOf('%')
  if (zone !== -1) {
    value = value.slice(0, zone)
  }
  let tail: string[] = []
  const lastColon = value.lastIndexOf(':')
  if (value.includes('.') && lastColon !== -1) {
    const v4 = parseV4(value.slice(lastColon + 1))
    if (v4 === null) {
      return null
    }
    tail = [(v4 >> BigInt(16)).toString(16), (v4 & BigInt(0xffff)).toString(16)]
    value = value.slice(0, lastColon + 1) + '0'
  }
  const halves = value.split('::')
  if (halves.length > 2) {
    return null
  }
  let groups: string[] = []
  if (halves.length === 2) {
    let left: string[] = []
    if (halves[0] !== '') {
      left = halves[0].split(':')
    }
    let right: string[] = []
    if (halves[1] !== '') {
      right = halves[1].split(':')
    }
    if (tail.length > 0) {
      right.pop()
    }
    const missing = 8 - left.length - right.length - tail.length
    if (missing < 1) {
      return null
    }
    groups = left.concat(new Array(missing).fill('0'), right, tail)
  } else {
    groups = value.split(':')
    if (tail.length > 0) {
      groups.pop()
    }
    groups = groups.concat(tail)
  }
  if (groups.length !== 8) {
    return null
  }
  let result = BigInt(0)
  for (const group of groups) {
    if (!/^[0-9a-f]{1,4}$/.test(group)) {
      return null
    }
    result = result * BigInt(65536) + BigInt(parseInt(group, 16))
  }
  return result
}

function parseAddress(text: string): { value: bigint; size: number } | null {
  const address = normalize(text)
  if (address.includes(':')) {
    const value = parseV6(address)
    if (value === null) {
      return null
    }
    return { value: value, size: 128 }
  }
  const value = parseV4(address)
  if (value === null) {
    return null
  }
  return { value: value, size: 32 }
}

export function parseRange(text: string): Range | null {
  const [address, prefix] = text.trim().split('/')
  const parsed = parseAddress(address)
  if (!parsed) {
    return null
  }
  let bits = parsed.size
  if (prefix !== undefined) {
    if (!/^\d{1,3}$/.test(prefix) || Number(prefix) > parsed.size) {
      return null
    }
    bits = Number(prefix)
  }
  return { value: parsed.value, bits: bits, size: parsed.size }
}

export function inRanges(ip: string, ranges: Range[]): boolean {
  const parsed = parseAddress(ip)
  if (!parsed) {
    return false
  }
  for (const range of ranges) {
    if (range.size !== parsed.size) {
      continue
    }
    const shift = BigInt(range.size - range.bits)
    if (parsed.value >> shift === range.value >> shift) {
      return true
    }
  }
  return false
}

async function trustedRanges(): Promise<Range[]> {
  if (Date.now() - proxyCache.at < PROXY_CACHE_MS) {
    return proxyCache.ranges
  }
  let ranges: Range[] = []
  try {
    const res = await fetch(process.env.API_URL + '/api/trusted-proxies', { cache: 'no-store' })
    if (res.ok) {
      const data = (await res.json()) as { proxies: string[] }
      for (const entry of data.proxies) {
        const range = parseRange(entry)
        if (range) {
          ranges.push(range)
        }
      }
    }
  } catch {
    ranges = proxyCache.ranges
  }
  proxyCache = { at: Date.now(), ranges: ranges }
  return ranges
}

function splitForwarded(forwarded: string | null): string[] {
  if (!forwarded) {
    return []
  }
  return forwarded
    .split(',')
    .map(function (part) {
      return normalize(part)
    })
    .filter(function (part) {
      return part !== ''
    })
}

function fromForwarded(forwarded: string | null): string | null {
  const hops = splitForwarded(forwarded)
  if (hops.length === 0) {
    return null
  }
  let trusted = Number(process.env.TRUSTED_PROXY_HOPS || '1')
  if (!Number.isInteger(trusted) || trusted < 1) {
    trusted = 1
  }
  let index = hops.length - trusted
  if (index < 0) {
    index = 0
  }
  return hops[index]
}

export function pickClientIp(forwarded: string | null, direct: string | null, ranges: Range[]): string | null {
  if (ranges.length === 0) {
    if (direct && !isPrivate(direct)) {
      return direct
    }
    const viaProxy = fromForwarded(forwarded)
    if (viaProxy) {
      return viaProxy
    }
    return direct
  }
  if (direct && !isPrivate(direct) && !inRanges(direct, ranges)) {
    return direct
  }
  const hops = splitForwarded(forwarded)
  for (let index = hops.length - 1; index >= 0; index--) {
    if (!inRanges(hops[index], ranges)) {
      return hops[index]
    }
  }
  if (hops.length > 0) {
    return hops[0]
  }
  return direct
}

export async function clientIp(forwarded: string | null, peer: string | null): Promise<string | null> {
  const ranges = await trustedRanges()
  return pickClientIp(forwarded, peerAddress(peer), ranges)
}
