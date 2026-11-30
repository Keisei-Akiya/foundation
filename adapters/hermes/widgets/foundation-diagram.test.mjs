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

test('loads and displays flow nodes, labeled edges, and branches read-only', () => {
  const id = 'flow-view'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({
    version: 1, type: 'flow', title: 'Decision flow',
    body: {
      nodes: [{ id: 'start', label: '開始' }, { id: 'yes', label: '承認' }, { id: 'no', label: '差戻し' }],
      edges: [{ from: 'start', to: 'yes', label: 'はい' }, { from: 'start', to: 'no', label: 'いいえ' }],
    },
  }))
  const state = app.init(id)
  assert.equal(state.error, '')
  assert.equal(state.type, 'flow')
  const rendered = app.render({ state, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: 'muted' } } })
  const text = JSON.stringify(rendered)
  for (const value of ['フロー図', '開始', '承認', '差戻し', 'はい', 'いいえ']) assert.match(text, new RegExp(value))
  assert.equal(reduce(state, 'a').marks.start, undefined)
  assert.equal(reduce(state, 's'), state)
  assert.equal(fs.existsSync(reviewPath(id)), false)
})

test('rejects malformed flow edges', () => {
  const id = 'bad-flow'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({
    version: 1, type: 'flow', title: 'Bad flow',
    body: { nodes: [{ id: 'start', label: '開始' }], edges: [{ from: 'start', to: 'missing', label: null }] },
  }))
  assert.match(app.init(id).error, /invalid flow edge/)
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
