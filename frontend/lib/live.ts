'use client'

import { useEffect, useRef } from 'react'

export type LiveType = 'status' | 'check'
export type LiveListener = (type: LiveType, data: string) => void

const TYPES: LiveType[] = ['status', 'check']

/** How long to wait before trying again after the stream could not open, like while AeroStatus restarts. */
const RETRY_MS = 30000

interface Connection {
  url: string
  source: EventSource | null
  listeners: Set<LiveListener>
  opened: boolean
  retry: number | null
}

const connections = new Map<string, Connection>()

function emit(connection: Connection, type: LiveType, data: string) {
  for (const listener of connection.listeners) {
    listener(type, data)
  }
}

function close(connection: Connection) {
  if (connection.source) {
    connection.source.close()
    connection.source = null
  }
  if (connection.retry !== null) {
    window.clearTimeout(connection.retry)
    connection.retry = null
  }
}

function open(connection: Connection) {
  close(connection)
  const source = new EventSource(connection.url)
  connection.source = source
  for (const type of TYPES) {
    source.addEventListener(type, function (event) {
      emit(connection, type, (event as MessageEvent).data)
    })
  }
  source.addEventListener('open', function () {
    if (connection.opened) {
      emit(connection, 'status', '{}')
    }
    connection.opened = true
  })
  source.addEventListener('error', function () {
    if (source.readyState !== EventSource.CLOSED) {
      return
    }
    connection.retry = window.setTimeout(function () {
      connection.retry = null
      if (connection.listeners.size > 0 && document.visibilityState === 'visible') {
        open(connection)
      }
    }, RETRY_MS)
  })
}

function onVisibility() {
  for (const connection of connections.values()) {
    if (document.visibilityState === 'hidden') {
      close(connection)
    } else if (!connection.source) {
      open(connection)
    }
  }
}

function subscribe(url: string, listener: LiveListener) {
  let connection = connections.get(url)
  if (!connection) {
    connection = { url: url, source: null, listeners: new Set(), opened: false, retry: null }
    connections.set(url, connection)
  }
  connection.listeners.add(listener)
  if (connections.size === 1 && connection.listeners.size === 1) {
    document.addEventListener('visibilitychange', onVisibility)
  }
  if (!connection.source && document.visibilityState === 'visible') {
    open(connection)
  }
  return function unsubscribe() {
    const current = connections.get(url)
    if (!current) {
      return
    }
    current.listeners.delete(listener)
    if (current.listeners.size === 0) {
      close(current)
      connections.delete(url)
    }
    if (connections.size === 0) {
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }
}

/**
 * Listens to a live stream from the server. Components on one page that use the same URL share one connection.
 * The connection closes while the tab is hidden, and listeners get a `status` event when it comes back, so they can catch up.
 */
export function useLive(url: string, listener: LiveListener) {
  const latest = useRef(listener)
  useEffect(function () {
    latest.current = listener
  })
  useEffect(
    function () {
      return subscribe(url, function (type, data) {
        latest.current(type, data)
      })
    },
    [url],
  )
}
