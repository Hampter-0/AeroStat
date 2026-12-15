'use client'

import Link from 'next/link'
import { useState, useTransition, type ReactNode } from 'react'
import {
  closestCenter,
  DndContext,
  DragOverlay,
  KeyboardSensor,
  MouseSensor,
  pointerWithin,
  TouchSensor,
  useDroppable,
  useSensor,
  useSensors,
  type CollisionDetection,
  type DragEndEvent,
  type DragOverEvent,
  type DragStartEvent,
} from '@dnd-kit/core'
import { arrayMove, SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from '@dnd-kit/sortable'
import { CSS } from '@dnd-kit/utilities'
import { GripVertical } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import { bulkServices, saveGroupOrder, saveServiceOrder } from '@/app/manage/(panel)/services/actions'
import { useToast } from '@/components/manage/toast/Toasts'
import { useStoredList } from '@/lib/use-stored-list'
import type { ManageGroup, ManageService } from '@/lib/services'
import BulkBar from './BulkBar'
import BoardHeading from './BoardHeading'
import GroupHeader from './GroupHeader'
import ServiceListRow, { type RowSortable, type ServiceStats } from './ServiceListRow'

const OTHER = ''
const GROUP_PREFIX = 'group:'
const DROP_PREFIX = 'drop:'

interface Active {
  kind: 'service' | 'group'
  id: string
  ids: string[]
  startOrder: Record<string, string[]>
}

function initialOrder(groups: ManageGroup[], services: ManageService[]): Record<string, string[]> {
  const order: Record<string, string[]> = { [OTHER]: [] }
  for (const group of groups) {
    order[group.id] = []
  }
  for (const service of services) {
    let key = OTHER
    if (service.group_id && order[service.group_id]) {
      key = service.group_id
    }
    order[key].push(service.id)
  }
  return order
}

function containerOf(order: Record<string, string[]>, id: string): string | null {
  for (const key of Object.keys(order)) {
    if (order[key].includes(id)) {
      return key
    }
  }
  return null
}

function blockNextClick() {
  function blockClick(clickEvent: MouseEvent) {
    clickEvent.preventDefault()
    clickEvent.stopPropagation()
  }
  window.addEventListener('click', blockClick, { capture: true, once: true })
  window.setTimeout(function () {
    window.removeEventListener('click', blockClick, { capture: true })
  }, 0)
}

const collide: CollisionDetection = function (args) {
  const type = args.active.data.current && args.active.data.current.type
  if (type === 'group') {
    const sections = args.droppableContainers.filter(function (item) {
      return item.data.current && item.data.current.type === 'group'
    })
    const onSection = pointerWithin({ ...args, droppableContainers: sections })
    if (onSection.length > 0) {
      return onSection
    }
    return closestCenter({ ...args, droppableContainers: sections })
  }
  const rows = args.droppableContainers.filter(function (item) {
    return item.data.current && item.data.current.type === 'service'
  })
  const onRow = pointerWithin({ ...args, droppableContainers: rows })
  if (onRow.length > 0) {
    return onRow
  }
  const zones = args.droppableContainers.filter(function (item) {
    return item.data.current && item.data.current.type === 'zone'
  })
  const onZone = pointerWithin({ ...args, droppableContainers: zones })
  if (onZone.length > 0) {
    return onZone
  }
  return closestCenter({ ...args, droppableContainers: rows })
}

function SortableRow({
  id,
  container,
  disabled,
  render,
}: {
  id: string
  container: string
  disabled: boolean
  render: (sortable: RowSortable | null) => ReactNode
}) {
  const { setNodeRef, setActivatorNodeRef, transform, transition, isDragging, listeners, attributes } = useSortable({
    id: id,
    data: { type: 'service', container: container },
    disabled: disabled,
  })
  if (disabled) {
    return render(null)
  }
  const { onKeyDown, onTouchStart, ...rowListeners } = listeners || {}
  return render({
    setNodeRef: setNodeRef,
    style: { transform: CSS.Translate.toString(transform), transition: transition },
    rowProps: rowListeners,
    handleProps: { ...attributes, onKeyDown: onKeyDown, onTouchStart: onTouchStart, ref: setActivatorNodeRef },
    dragging: isDragging,
  })
}

function SortableSection({
  id,
  disabled,
  className,
  render,
}: {
  id: string
  disabled: boolean
  className: string
  render: (grab: Record<string, unknown> | undefined, handle: Record<string, unknown> | undefined, dropRef: (element: HTMLElement | null) => void) => ReactNode
}) {
  const { setNodeRef, setActivatorNodeRef, transform, transition, isDragging, listeners, attributes } = useSortable({
    id: GROUP_PREFIX + id,
    data: { type: 'group' },
    disabled: disabled,
  })
  const { setNodeRef: setDropRef } = useDroppable({ id: DROP_PREFIX + id, data: { type: 'zone', container: id } })
  let grab = undefined
  let handle = undefined
  if (!disabled) {
    const { onKeyDown, onTouchStart, ...headingListeners } = listeners || {}
    grab = headingListeners
    handle = { ...attributes, onKeyDown: onKeyDown, onTouchStart: onTouchStart, ref: setActivatorNodeRef }
  }
  let sectionClass = className
  if (isDragging) {
    sectionClass = sectionClass + ' dragging'
  }
  return (
    <section ref={setNodeRef} style={{ transform: CSS.Translate.toString(transform), transition: transition }} className={sectionClass} data-group-section={id}>
      {render(grab, handle, setDropRef)}
    </section>
  )
}

function OtherSection({ className, render }: { className: string; render: (dropRef: (element: HTMLElement | null) => void) => ReactNode }) {
  const { setNodeRef } = useDroppable({ id: DROP_PREFIX + OTHER, data: { type: 'zone', container: OTHER } })
  return <section className={className}>{render(setNodeRef)}</section>
}

function doneText(action: string, done: number): string {
  let noun = done + ' services'
  if (done === 1) {
    noun = '1 service'
  }
  const verbs: Record<string, string> = {
    delete: 'deleted',
    pause: 'paused',
    resume: 'resumed',
    move: 'moved',
  }
  let verb = 'changed'
  if (verbs[action]) {
    verb = verbs[action]
  }
  return noun + ' ' + verb
}

export default function ServiceBoard({
  groups,
  services,
  stats,
  statuses,
  slowIds,
  canCreate,
  canEdit,
  canDelete,
  canEditGroups,
  canDeleteGroups,
}: {
  groups: ManageGroup[]
  services: ManageService[]
  stats: Record<string, ServiceStats>
  statuses: Record<string, string | null>
  slowIds: string[]
  canCreate: boolean
  canEdit: boolean
  canDelete: boolean
  canEditGroups: boolean
  canDeleteGroups: boolean
}) {
  const show = useToast()
  const [order, setOrder] = useState(function () {
    return initialOrder(groups, services)
  })
  const [groupOrder, setGroupOrder] = useState(function () {
    return groups.map(function (group) {
      return group.id
    })
  })
  const [selected, setSelected] = useState<string[]>([])
  const [lastPicked, setLastPicked] = useState<string | null>(null)
  const [active, setActive] = useState<Active | null>(null)
  const [dropInto, setDropInto] = useState<string | null>(null)
  const [collapsed, setCollapsed] = useStoredList('aerostat-collapsed-groups')
  const [busy, startBusy] = useTransition()
  const sensors = useSensors(
    useSensor(MouseSensor, { activationConstraint: { distance: 6 } }),
    useSensor(TouchSensor, { activationConstraint: { delay: 120, tolerance: 6 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  )

  const byId = new Map<string, ManageService>()
  for (const service of services) {
    byId.set(service.id, service)
  }
  const groupById = new Map<string, ManageGroup>()
  for (const group of groups) {
    groupById.set(group.id, group)
  }

  const selectable = canEdit || canDelete
  const canDrag = canEdit

  function visible(key: string): string[] {
    const ids = order[key] || []
    if (!active || active.kind !== 'service' || active.ids.length < 2) {
      return ids
    }
    return ids.filter(function (id) {
      return id === active.id || !active.ids.includes(id)
    })
  }

  const sectionKeys = groupOrder.concat([OTHER])
  const allVisible: string[] = []
  for (const key of sectionKeys) {
    for (const id of visible(key)) {
      allVisible.push(id)
    }
  }

  function select(id: string, checked: boolean, shift: boolean) {
    let picked = [id]
    if (shift && lastPicked !== null) {
      const from = allVisible.indexOf(lastPicked)
      const to = allVisible.indexOf(id)
      if (from !== -1 && to !== -1) {
        picked = allVisible.slice(Math.min(from, to), Math.max(from, to) + 1)
      }
    }
    setLastPicked(id)
    if (checked) {
      setSelected(
        selected.concat(
          picked.filter(function (item) {
            return !selected.includes(item)
          }),
        ),
      )
    } else {
      setSelected(
        selected.filter(function (item) {
          return !picked.includes(item)
        }),
      )
    }
  }

  function selectGroup(key: string, checked: boolean) {
    const ids = visible(key)
    if (checked) {
      setSelected(
        selected.concat(
          ids.filter(function (id) {
            return !selected.includes(id)
          }),
        ),
      )
    } else {
      setSelected(
        selected.filter(function (id) {
          return !ids.includes(id)
        }),
      )
    }
  }

  function toggleCollapsed(key: string) {
    if (collapsed.includes(key)) {
      setCollapsed(
        collapsed.filter(function (item) {
          return item !== key
        }),
      )
    } else {
      setCollapsed(collapsed.concat([key]))
    }
  }

  function collapseAll() {
    setCollapsed(sectionKeys.slice())
  }

  function expandAll() {
    setCollapsed([])
  }

  function draggedIds(id: string): string[] {
    if (!selected.includes(id)) {
      return [id]
    }
    const ids: string[] = []
    for (const key of sectionKeys) {
      for (const item of order[key] || []) {
        if (selected.includes(item)) {
          ids.push(item)
        }
      }
    }
    return ids
  }

  function saveServices(next: Record<string, string[]>, previous: Record<string, string[]>, key: string) {
    setOrder(next)
    let groupId: string | null = key
    if (key === OTHER) {
      groupId = null
    }
    startBusy(async function () {
      const error = await saveServiceOrder(groupId, next[key])
      if (error) {
        setOrder(previous)
        show(error, 'error')
      }
    })
  }

  function saveGroups(next: string[]) {
    const previous = groupOrder
    setGroupOrder(next)
    startBusy(async function () {
      const error = await saveGroupOrder(next)
      if (error) {
        setGroupOrder(previous)
        show(error, 'error')
      }
    })
  }

  function dragStart(event: DragStartEvent) {
    const id = String(event.active.id)
    if (id.startsWith(GROUP_PREFIX)) {
      setActive({ kind: 'group', id: id.slice(GROUP_PREFIX.length), ids: [], startOrder: order })
      return
    }
    setActive({ kind: 'service', id: id, ids: draggedIds(id), startOrder: order })
  }

  function overContainer(over: DragOverEvent['over']): string | null {
    if (!over) {
      return null
    }
    const data = over.data.current
    if (data && data.type === 'zone') {
      return String(data.container)
    }
    return containerOf(order, String(over.id))
  }

  function dragOver(event: DragOverEvent) {
    if (!active || active.kind !== 'service' || !event.over) {
      return
    }
    const id = String(event.active.id)
    const from = containerOf(order, id)
    const to = overContainer(event.over)
    if (from === null || to === null) {
      setDropInto(null)
      return
    }
    if (collapsed.includes(to) && to !== from) {
      setDropInto(to)
      return
    }
    setDropInto(null)
    if (from === to) {
      return
    }
    const overId = String(event.over.id)
    const target = (order[to] || []).slice()
    let index = target.length
    const overIndex = target.indexOf(overId)
    if (overIndex !== -1) {
      index = overIndex
      const moving = event.active.rect.current.translated
      if (moving && moving.top > event.over.rect.top + event.over.rect.height / 2) {
        index = overIndex + 1
      }
    }
    const next = { ...order }
    next[from] = order[from].filter(function (item) {
      return item !== id
    })
    target.splice(index, 0, id)
    next[to] = target
    setOrder(next)
  }

  function dragCancel() {
    if (active && active.kind === 'service') {
      setOrder(active.startOrder)
    }
    setActive(null)
    setDropInto(null)
  }

  function dragEnd(event: DragEndEvent) {
    blockNextClick()
    const current = active
    const into = dropInto
    setActive(null)
    setDropInto(null)
    if (!current) {
      return
    }
    if (current.kind === 'group') {
      const overId = event.over ? String(event.over.id) : ''
      if (!overId.startsWith(GROUP_PREFIX)) {
        return
      }
      const from = groupOrder.indexOf(current.id)
      const to = groupOrder.indexOf(overId.slice(GROUP_PREFIX.length))
      if (from !== -1 && to !== -1 && from !== to) {
        saveGroups(arrayMove(groupOrder, from, to))
      }
      return
    }
    if (!event.over) {
      setOrder(current.startOrder)
      return
    }
    let key = containerOf(order, current.id)
    if (key === null) {
      setOrder(current.startOrder)
      return
    }
    let list = order[key].slice()
    if (into !== null) {
      key = into
      list = (order[into] || []).concat([current.id])
    } else {
      const overId = String(event.over.id)
      const from = list.indexOf(current.id)
      const to = list.indexOf(overId)
      if (to !== -1 && from !== to) {
        list = arrayMove(list, from, to)
      }
    }
    const others = current.ids.filter(function (item) {
      return item !== current.id
    })
    const next: Record<string, string[]> = {}
    for (const name of Object.keys(order)) {
      next[name] = order[name].filter(function (item) {
        return item !== current.id && !others.includes(item)
      })
    }
    const at = list.indexOf(current.id)
    const rest = list.filter(function (item) {
      return !current.ids.includes(item)
    })
    const before = list.slice(0, at).filter(function (item) {
      return !current.ids.includes(item)
    }).length
    next[key] = rest.slice(0, before).concat(current.ids, rest.slice(before))
    if (next[key].join('\n') === (current.startOrder[key] || []).join('\n')) {
      setOrder(current.startOrder)
      return
    }
    saveServices(next, current.startOrder, key)
  }

  function runBulk(action: string, groupId: string | null) {
    const ids = selected.slice()
    startBusy(async function () {
      const result = await bulkServices(ids, action, groupId)
      if (result.error) {
        show(result.error, 'error')
        return
      }
      show(doneText(action, result.done), 'success')
      setSelected([])
    })
  }

  function clearSelection() {
    setSelected([])
  }

  function renderRow(id: string, key: string) {
    const service = byId.get(id)
    if (!service) {
      return null
    }
    return (
      <SortableRow
        key={id}
        id={id}
        container={key}
        disabled={!canDrag}
        render={function (sortable) {
          return (
            <ServiceListRow
              service={service}
              groupKey={key}
              status={statuses[id]}
              stats={stats[id]}
              selectable={selectable}
              selected={selected.includes(id)}
              onSelect={select}
              sortable={sortable}
              overlayCount={0}
            />
          )
        }}
      />
    )
  }

  function renderRows(key: string) {
    const ids = visible(key)
    const rows: React.ReactNode[] = []
    for (const id of ids) {
      rows.push(renderRow(id, key))
    }
    if (ids.length === 0) {
      let empty = 'No services in this group yet.'
      if (key === OTHER) {
        empty = 'Drop a service here to take it out of its group.'
      }
      rows.push(
        <p className="manage-empty" key="empty">
          {empty}
        </p>,
      )
    }
    let rowsClass = 'board-rows'
    if (canDrag) {
      rowsClass = 'board-rows can-drag'
    }
    return (
      <SortableContext items={ids} strategy={verticalListSortingStrategy}>
        <div className={rowsClass}>{rows}</div>
      </SortableContext>
    )
  }

  function groupStatus(ids: string[]) {
    if (ids.length === 0) {
      return null
    }
    let checked = 0
    let down = 0
    let slow = false
    for (const id of ids) {
      const service = byId.get(id)
      if (!service || service.paused_at) {
        continue
      }
      const status = statuses[id]
      if (status === 'online' || status === 'offline') {
        checked = checked + 1
      }
      if (status === 'offline') {
        down = down + 1
      }
      if (status === 'online' && slowIds.includes(id)) {
        slow = true
      }
    }
    let text = 'Operational'
    let tone = ''
    let kind: GlyphKind = 'check'
    if (checked === 0) {
      text = 'Not checked yet'
      tone = ' pending'
      kind = 'pending'
    } else if (down > 0 && down === checked) {
      text = 'Outage'
      tone = ' down'
      kind = 'alert'
    } else if (down > 0) {
      text = 'Partial outage'
      tone = ' down'
      kind = 'alert'
    } else if (slow) {
      text = 'Degraded performance'
      tone = ' slow'
      kind = 'alert'
    }
    return (
      <span className="live-section-status">
        <span className={'live-check' + tone}>
          <StatusGlyph kind={kind} size={20} />
        </span>
        <span className="board-status-text">{text}</span>
      </span>
    )
  }

  function renderSection(key: string) {
    const ids = visible(key)
    const group = groupById.get(key)
    const isOpen = !collapsed.includes(key)
    let allPicked = ids.length > 0
    for (const id of ids) {
      if (!selected.includes(id)) {
        allPicked = false
      }
    }

    let className = 'board-section'
    if (dropInto === key) {
      className = className + ' drop-over'
    }

    let label = 'Other'
    if (group) {
      label = group.name
    }

    function toggle() {
      toggleCollapsed(key)
    }

    function pickAll(event: React.ChangeEvent<HTMLInputElement>) {
      selectGroup(key, event.target.checked)
    }

    let lead = null
    if (selectable) {
      lead = (
        <input
          type="checkbox"
          className="row-select"
          checked={allPicked}
          onChange={pickAll}
          disabled={ids.length === 0}
          aria-label={'Select all in ' + label}
        />
      )
    }

    function body(dropRef: (element: HTMLElement | null) => void, header: ReactNode) {
      return (
        <div ref={dropRef} className="board-drop">
          {header}
          {isOpen && (
            <div className="board-services">
              {renderRows(key)}
              {group && canCreate && (
                <Link href={'/manage/services/new?group=' + encodeURIComponent(group.id)} className="link-button add-to-group">
                  + Add service to {group.name}
                </Link>
              )}
            </div>
          )}
        </div>
      )
    }

    if (!group) {
      return (
        <OtherSection
          key="section-other"
          className={className}
          render={function (dropRef) {
            return body(
              dropRef,
              <BoardHeading name="Other" badges={null} lead={lead} status={groupStatus(ids)} actions={null} handle={null} open={isOpen} onToggle={toggle} />,
            )
          }}
        />
      )
    }

    return (
      <SortableSection
        key={'section-' + key}
        id={key}
        disabled={!canEditGroups}
        className={className}
        render={function (grab, handleProps, dropRef) {
          let handle = null
          if (handleProps) {
            handle = (
              <button type="button" className="drag-handle" aria-label={'Move the group ' + label} title="Drag to move" {...handleProps}>
                <GripVertical />
              </button>
            )
          }
          return body(
            dropRef,
            <GroupHeader
              id={group.id}
              name={group.name}
              notifyTogether={group.notify_together}
              resendMinutes={group.resend_minutes}
              showOnPage={group.show_on_page}
              openByDefault={group.open_by_default}
              serviceCount={(order[key] || []).length}
              canEdit={canEditGroups}
              canDelete={canDeleteGroups}
              handle={handle}
              onGrab={grab}
              lead={lead}
              status={groupStatus(ids)}
              open={isOpen}
              onToggle={toggle}
            />,
          )
        }}
      />
    )
  }

  const draggingServices = active !== null && active.kind === 'service'
  const sections: React.ReactNode[] = []
  for (const key of groupOrder) {
    sections.push(renderSection(key))
  }
  if (visible(OTHER).length > 0 || draggingServices) {
    sections.push(renderSection(OTHER))
  }

  let overlay = null
  if (active && active.kind === 'service') {
    const service = byId.get(active.id)
    if (service) {
      overlay = (
        <ServiceListRow
          service={service}
          groupKey=""
          status={statuses[active.id]}
          stats={stats[active.id]}
          selectable={selectable}
          selected={selected.includes(active.id)}
          onSelect={select}
          sortable={null}
          overlayCount={active.ids.length}
        />
      )
    }
  }
  if (active && active.kind === 'group') {
    const group = groupById.get(active.id)
    if (group) {
      overlay = (
        <div className="drag-overlay">
          <BoardHeading
            name={group.name}
            badges={null}
            lead={null}
            status={groupStatus(order[group.id] || [])}
            actions={null}
            handle={
              <span className="drag-handle">
                <GripVertical />
              </span>
            }
            open={false}
            onToggle={function () {}}
          />
        </div>
      )
    }
  }

  const groupItems = groupOrder.map(function (key) {
    return GROUP_PREFIX + key
  })

  return (
    <div className="service-board">
      <div className="board-tools">
        <div className="board-collapse">
          <button type="button" className="link-button" onClick={expandAll}>
            Expand all
          </button>
          <button type="button" className="link-button" onClick={collapseAll}>
            Collapse all
          </button>
        </div>
      </div>
      {sections.length === 0 && <p className="manage-empty">No services yet.</p>}
      {sections.length > 0 && (
        <DndContext
          id="service-board"
          sensors={sensors}
          collisionDetection={collide}
          onDragStart={dragStart}
          onDragOver={dragOver}
          onDragEnd={dragEnd}
          onDragCancel={dragCancel}
        >
          <SortableContext items={groupItems} strategy={verticalListSortingStrategy}>
            <div className="live-service-list board-list">{sections}</div>
          </SortableContext>
          <DragOverlay>{overlay}</DragOverlay>
        </DndContext>
      )}
      {selected.length > 0 && (
        <BulkBar
          count={selected.length}
          groups={groups}
          canEdit={canEdit}
          canDelete={canDelete}
          busy={busy}
          onAction={runBulk}
          onClear={clearSelection}
        />
      )}
    </div>
  )
}
