import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import register from './foundation-diagram.mjs'

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'foundation-tree-review-'))
process.env.HERMES_HOME = root
const diagrams = path.join(root, 'plugin-data/foundation/diagrams')
fs.mkdirSync(diagrams, { recursive: true })
let app
const element = (type, props, ...children) => ({ type, props, children })
register({
  Text: 'Text',
  Dialog: 'Dialog',
  Overlay: 'Overlay',
  h: element,
  defineWidgetApp: value => { app = value },
})

test.after(() => fs.rmSync(root, { recursive: true, force: true }))

test('registers under the foundation-diagram widget command', () => {
  assert.equal(app.id, 'foundation-diagram')
  assert.equal(app.usage, 'usage: /foundation-diagram <ID>')
})

function writeTree(id, nodes = [{ id: 'root', label: 'Root', parent: null }, { id: 'leaf', label: 'Leaf', parent: 'root' }]) {
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'tree', title: 'Test tree', body: { nodes } }))
}

function reduce(state, ch, key = {}) {
  return app.reduce(state, { ch, key: sdkKey(key) })
}

function sdkKey(overrides = {}) {
  return {
    ctrl: false, meta: false, super: false, shift: false, alt: false,
    upArrow: false, downArrow: false, leftArrow: false, rightArrow: false,
    return: false, backspace: false, delete: false, escape: false, tab: false,
    pageUp: false, pageDown: false, wheelUp: false, wheelDown: false,
    home: false, end: false, ...overrides,
  }
}

function reviewPath(id) {
  return path.join(diagrams, `${id}.review.json`)
}

test('malformed review results are never overwritten', () => {
  for (const contents of ['{', '{"version":2,"marks":{}}', '{"version":1,"marks":{"root":"unknown"}}']) {
    const id = `bad-${Math.random().toString(36).slice(2)}`
    writeTree(id)
    fs.writeFileSync(reviewPath(id), contents)
    const before = fs.readFileSync(reviewPath(id))
    const loaded = app.init(id)
    assert.match(loaded.error, /invalid review result|SyntaxError/)
    const after = reduce(loaded, 's')
    assert.match(after.error, /invalid review result|SyntaxError/)
    assert.deepEqual(fs.readFileSync(reviewPath(id)), before)
  }
})

test('read failures and review symlinks are reported and preserved', () => {
  const id = 'read-failure'
  fs.mkdirSync(path.join(diagrams, `${id}.json`))
  const failed = app.init(id)
  assert.notEqual(failed.error, '')
  assert.match(JSON.stringify(app.render({ state: failed, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } })), /読み込めない/)
  fs.rmSync(path.join(diagrams, `${id}.json`), { recursive: true })

  writeTree(id)
  const outside = path.join(root, 'outside.json')
  fs.writeFileSync(outside, '{"version":1,"marks":{}}')
  fs.symlinkSync(outside, reviewPath(id))
  const linked = app.init(id)
  assert.match(linked.error, /unsafe file destination/)
  const after = reduce(linked, 's')
  assert.match(after.error, /unsafe file destination/)
  assert.equal(fs.readlinkSync(reviewPath(id)), outside)
})

test('symlinked storage ancestors are rejected', () => {
  const realHome = process.env.HERMES_HOME
  const linkedHome = path.join(root, 'linked-home')
  fs.symlinkSync(realHome, linkedHome)
  process.env.HERMES_HOME = linkedHome
  const state = app.init('save-reload')
  assert.match(state.error, /unsafe diagram storage directory/)
  process.env.HERMES_HOME = realHome
})

test('external edits between load and save are not lost', () => {
  const id = 'external-change'
  writeTree(id)
  let state = app.init(id)
  state = reduce(state, 'a')
  const external = Buffer.from('{"version":1,"marks":{"root":"hold"}}')
  fs.writeFileSync(reviewPath(id), external)
  const result = reduce(state, 's')
  assert.match(result.error, /changed externally/)
  assert.deepEqual(fs.readFileSync(reviewPath(id)), external)
})

test('tree edits, deletion, and corruption prevent saving stale review marks', () => {
  for (const [suffix, change] of [
    ['edited', file => fs.writeFileSync(file, JSON.stringify({ version: 1, type: 'tree', title: 'Changed', body: { nodes: [{ id: 'root', label: 'Changed', parent: null }] } }))],
    ['deleted', file => fs.unlinkSync(file)],
    ['corrupt', file => fs.writeFileSync(file, '{')],
  ]) {
    const id = `tree-external-${suffix}`
    writeTree(id)
    const priorReview = Buffer.from('{"version":1,"marks":{"root":"hold"}}')
    fs.writeFileSync(reviewPath(id), priorReview)
    let state = app.init(id)
    state = reduce(state, 'a')
    change(path.join(diagrams, `${id}.json`))
    const result = reduce(state, 's')
    assert.match(result.error, /logic tree changed externally/)
    assert.deepEqual(fs.readFileSync(reviewPath(id)), priorReview)
  }
})

test('SDK arrow and return keys navigate, toggle branches, and mark the selected node', () => {
  const id = 'sdk-key-shape'
  writeTree(id, [
    { id: 'root', label: 'Root', parent: null },
    { id: 'branch', label: 'Branch', parent: 'root' },
    { id: 'target', label: 'Target', parent: 'branch' },
    { id: 'sibling', label: 'Sibling', parent: 'root' },
  ])
  let state = app.init(id)
  state = reduce(state, '', { downArrow: true })
  assert.equal(state.selected, 1)
  state = reduce(state, '', { upArrow: true })
  assert.equal(state.selected, 0)
  state = reduce(state, '', { downArrow: true })
  assert.equal(state.selected, 1)
  state = reduce(state, '', { leftArrow: true })
  assert.deepEqual(state.collapsed, ['branch'])
  state = reduce(state, '', { return: true })
  assert.deepEqual(state.collapsed, [])
  state = reduce(state, '', { return: true })
  assert.deepEqual(state.collapsed, ['branch'])
  state = reduce(state, '', { return: true })
  assert.deepEqual(state.collapsed, [])
  state = reduce(state, '', { downArrow: true })
  assert.equal(state.nodes[state.selected].id, 'target')
  state = reduce(state, 'a')
  assert.equal(state.marks.target, 'agree')
  assert.equal(state.selected, 2)
  assert.equal(reduce(state, '', { return: true }).selected, 1)
})

test('long diagram IDs accepted by the CLI are accepted by the widget', () => {
  const id = `_${'a'.repeat(79)}`
  writeTree(id)
  const state = app.init(id)
  assert.equal(state.error, '')
  assert.equal(state.id, id)
})

test('duplicate IDs, cycles, and invalid root structure are rejected', () => {
  const cases = [
    { nodes: [{ id: 'root', label: 'Root', parent: null }, { id: 'root', label: 'Dup', parent: 'root' }], error: /duplicate node id/ },
    { nodes: [{ id: 'root', label: 'Root', parent: null }, { id: 'a', label: 'A', parent: 'b' }, { id: 'b', label: 'B', parent: 'a' }], error: /cycle detected/ },
    { nodes: [{ id: 'a', label: 'A', parent: null }, { id: 'b', label: 'B', parent: null }], error: /exactly one root/ },
  ]
  for (const [index, entry] of cases.entries()) {
    const id = `malformed-${index}`
    writeTree(id, entry.nodes)
    assert.match(app.init(id).error, entry.error)
  }
})

test('checklist widget preserves unanswered state, toggles, saves, and reloads CLI state shape', () => {
  const id = 'checklist-widget'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'checklist', title: '確認', body: { items: [{ id: 'a', label: '調査する' }, { id: 'b', label: '結論を記録' }] } }))
  let state = app.init(id)
  assert.equal(state.error, '')
  assert.equal(state.checks.a, undefined)
  assert.match(JSON.stringify(app.render({ state, t: { color: { label: '', error: 'error', primary: 'primary', text: '', muted: '' } } })), /\[\?\] 調査する/)
  state = reduce(state, ' ', { return: true })
  assert.equal(state.checks.a, true)
  state = reduce(state, 's')
  assert.equal(state.error, '')
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(diagrams, `${id}.checklist.json`), 'utf8')), { version: 1, checks: { a: true } })
  assert.deepEqual(app.init(id).checks, { a: true })
})

test('corrupt checklist states and external edits are never overwritten', () => {
  const id = 'checklist-corrupt'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'checklist', title: '確認', body: { items: [{ id: 'a', label: '項目' }] } }))
  const statePath = path.join(diagrams, `${id}.checklist.json`)
  fs.writeFileSync(statePath, '{')
  const corrupt = Buffer.from(fs.readFileSync(statePath))
  const rejected = app.init(id)
  assert.match(rejected.error, /corrupt checklist state|SyntaxError/)
  assert.deepEqual(reduce(rejected, 's'), rejected)
  assert.deepEqual(fs.readFileSync(statePath), corrupt)

  fs.unlinkSync(statePath)
  let state = app.init(id)
  state = reduce(state, ' ', { return: true })
  const external = Buffer.from('{"version":1,"checks":{"a":false}}')
  fs.writeFileSync(statePath, external)
  const result = reduce(state, 's')
  assert.match(result.error, /changed externally/)
  assert.deepEqual(fs.readFileSync(statePath), external)
})

test('checklist save refuses while a cooperating CLI writer owns the shared lock', () => {
  const id = 'checklist-lock'
  const docPath = path.join(diagrams, `${id}.json`)
  const statePath = path.join(diagrams, `${id}.checklist.json`)
  const lockPath = path.join(diagrams, `.${id}.write.lock`)
  fs.writeFileSync(docPath, JSON.stringify({ version: 1, type: 'checklist', title: '確認', body: { items: [{ id: 'a', label: '項目' }] } }))
  let state = app.init(id)
  state = reduce(state, ' ', { return: true })
  fs.writeFileSync(lockPath, 'held by cooperating writer')
  const result = reduce(state, 's')
  assert.match(result.error, /write lock/)
  assert.equal(fs.existsSync(statePath), false)
  fs.unlinkSync(lockPath)
})

test('quadrant widget renders axes, Japanese labels, coordinates, and rejects edits', () => {
  const id = 'quadrant-widget'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'quadrant', title: '優先度', body: { x_label: '効果', y_label: '緊急度', points: [{ id: 'a', label: '対応', x: 4, y: -2 }] } }))
  const state = app.init(id)
  assert.equal(state.type, 'quadrant')
  const rendered = JSON.stringify(app.render({ state, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } }))
  assert.match(rendered, /横: 効果  縦: 緊急度/)
  assert.match(rendered, /\(4, -2\) 対応/)
  assert.equal(reduce(state, ' '), state)
})

test('checklist and quadrant text is clipped by display cells at grapheme boundaries', () => {
  const long = '界e\u0301'.repeat(1000)
  const colors = { label: '', error: 'error', primary: 'primary', text: '', muted: '' }
  const renderedStrings = state => {
    const texts = []
    const visit = value => {
      if (!value || typeof value !== 'object') return
      if (value.type === 'Text') texts.push(value.children.join(''))
      value.children?.forEach(visit)
    }
    visit(app.render({ state, t: { color: colors } }))
    return texts
  }
  const width = text => [...text].reduce((cells, character) => cells + (/\p{Mark}/u.test(character) ? 0 : /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe10-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1faff}]/u.test(character) ? 2 : 1), 0)

  const checklistId = 'long-checklist'
  fs.writeFileSync(path.join(diagrams, `${checklistId}.json`), JSON.stringify({ version: 1, type: 'checklist', title: long, body: { items: [{ id: 'item', label: long }] } }))
  const checklistLines = renderedStrings(app.init(checklistId))
  assert.ok(checklistLines.some(line => line.endsWith('…')))
  assert.ok(checklistLines.every(line => width(line) <= 86))
  assert.ok(checklistLines.some(line => line.includes('界e\u0301')))

  const quadrantId = 'long-quadrant'
  fs.writeFileSync(path.join(diagrams, `${quadrantId}.json`), JSON.stringify({ version: 1, type: 'quadrant', title: long, body: { x_label: long, y_label: long, points: [{ id: 'point', label: long, x: 1, y: 1 }] } }))
  const quadrantLines = renderedStrings(app.init(quadrantId))
  assert.ok(quadrantLines.some(line => line.endsWith('…')))
  assert.ok(quadrantLines.every(line => width(line) <= 86))
  assert.ok(quadrantLines.some(line => line.includes('界e\u0301')))
})

test('normal save and reload persists marks', () => {
  const id = 'save-reload'
  writeTree(id)
  let state = app.init(id)
  state = reduce(state, 'a')
  assert.equal(state.dirty, true)
  state = reduce(state, 's')
  assert.equal(state.error, '')
  assert.equal(state.dirty, false)
  assert.deepEqual(JSON.parse(fs.readFileSync(reviewPath(id), 'utf8')), { version: 1, marks: { root: 'agree' } })
  assert.deepEqual(app.init(id).marks, { root: 'agree' })
})
