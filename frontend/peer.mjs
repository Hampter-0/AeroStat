import crypto from 'node:crypto'
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'

const SHARED_KEYS = ['NEXT_SERVER_ACTIONS_ENCRYPTION_KEY']

function loadSecrets() {
  let text = ''
  try {
    text = fs.readFileSync(path.join(process.env.SECRETS_DIR || '/secrets', 'aerostat.env'), 'utf8')
  } catch {
    return
  }
  for (const line of text.split(/\r?\n/)) {
    const at = line.indexOf('=')
    if (at === -1) {
      continue
    }
    const key = line.slice(0, at).trim()
    if (SHARED_KEYS.includes(key) && !process.env[key]) {
      process.env[key] = line.slice(at + 1).trim()
    }
  }
}

loadSecrets()

const token = crypto.randomBytes(16).toString('hex')
process.env.AEROSTATUS_PEER_TOKEN = token
const prefix = token + '|'
const emit = http.Server.prototype.emit

http.Server.prototype.emit = function (event, request) {
  if (event === 'request' && request && request.headers) {
    const current = request.headers['x-aerostatus-peer']
    if (typeof current !== 'string' || !current.startsWith(prefix)) {
      let address = ''
      if (request.socket && request.socket.remoteAddress) {
        address = request.socket.remoteAddress
      }
      request.headers['x-aerostatus-peer'] = prefix + address
    }
  }
  return emit.apply(this, arguments)
}
