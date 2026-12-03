import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import register from './foundation-diagram.mjs'

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'foundation-tree-review-'))
const cliStub = path.join(root, 'foundation-stub')
fs.writeFileSync(cliStub, '#!/bin/sh\nprintf "%s\\n" "$@" > "$FOUNDATION_TEST_ARGS"\nprintf "%s\\n" "$HERMES_HOME" > "$FOUNDATION_TEST_HOME"\nprintf "優先度\\r\\n  緊急度 ↑\\r\\n100 │ 0 ─ 1\\r\\n  0 │ ─ ┼ ─\\r\\n-100 │ 2 ─ 3\\r\\n    └────→ 効果\\r\\n凡例: 記号 [ラベル] (x, y)\\r\\n0 [北東] (40, 50)\\r\\n1 [北西] (-40, 50)\\r\\n2 [南西] (-40, -50)\\r\\n3 [南東] (40, -50)\\r\\n"\n', { mode: 0o755 })
process.env.FOUNDATION_BIN = cliStub
process.env.FOUNDATION_TEST_ARGS = path.join(root, 'cli-args')
process.env.FOUNDATION_TEST_HOME = path.join(root, 'cli-home')
process.env.HERMES_HOME = root
const diagrams = path.join(root, 'plugin-data/foundation/diagrams')
fs.mkdirSync(diagrams, { recursive: true })
let app
const chartCalls = []
const element = (type, props, ...children) => ({ type, props, children })
register({
  Text: 'Text',
  Dialog: 'Dialog',
  Overlay: 'Overlay',
  h: element,
  gauge: (ratio, width) => { chartCalls.push(['gauge', ratio, width]); return 'G'.repeat(width) },
  hbars: (values, width) => { chartCalls.push(['hbars', values, width]); return values.map(() => 'H'.repeat(width)) },
  sparkline: (series, width) => {
    chartCalls.push(['sparkline', series, width])
    if (!series.length) return ' '.repeat(Math.max(0, width))
    const view = series.slice(-Math.max(1, width))
    const min = Math.min(...view)
    const range = Math.max(...view) - min || 1
    return view.map(value => '▁▂▃▄▅▆▇█'[Math.min(7, Math.floor(((value - min) / range) * 8))]).join('').padStart(width)
  },
  defineWidgetApp: value => { app = value },
})

test.after(() => fs.rmSync(root, { recursive: true, force: true }))

test('form widget handles tagged answers, committed Japanese text, and saves a separate result snapshot', () => {
  const id = 'form-roundtrip'
  writeDocument(id, { version: 1, type: 'form', title: '申請', body: { items: [
    { kind: 'single-choice', id: 'choice', label: '色', options: [{ id: 'red', label: '赤' }, { id: 'blue', label: '青' }] },
    { kind: 'multiple-choice', id: 'multi', label: '複数', options: [{ id: 'one', label: '一' }, { id: 'two', label: '二' }] },
    { kind: 'yes-no', id: 'confirm', label: '確認' },
    { kind: 'free-text', id: 'note', label: '自由記述' },
  ] } })
  let state = app.init(id)
  assert.equal(state.type, 'form')
  state = reduce(state, '2')
  state = reduce(state, '', { downArrow: true })
  state = reduce(state, '1')
  state = reduce(state, '2')
  state = reduce(state, '', { downArrow: true })
  state = reduce(state, 'y')
  state = reduce(state, '', { downArrow: true })
  state = reduce(state, '日本語のコミット文字列')
  state = reduce(state, '', { return: true })
  assert.equal(state.answers.note.value, '日本語のコミット文字列')
  state = reduce(state, 's', { ctrl: true })
  assert.equal(state.error, '')
  const result = JSON.parse(fs.readFileSync(path.join(diagrams, `${id}.result.json`), 'utf8'))
  assert.equal(result.answers.choice.value, 'blue')
  assert.deepEqual(result.answers.multi.value, ['one', 'two'])
  assert.equal(result.answers.confirm.value, true)
  assert.equal(result.answers.note.value, '日本語のコミット文字列')
  assert.match(JSON.stringify(app.render({ state, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: 'muted' } } })), /日本語のコミット文字列/)
})

test('partially answered form is omitted from no-argument list but reopens by ID with saved answers', () => {
  const id = 'form-partial-reopen'
  writeDocument(id, { version: 1, type: 'form', title: '途中回答', body: { items: [
    { kind: 'yes-no', id: 'confirmed', label: '確認済み' },
    { kind: 'free-text', id: 'details', label: '詳細' },
  ] } })
  fs.writeFileSync(path.join(diagrams, `${id}.result.json`), JSON.stringify({
    version: 1,
    answers: { confirmed: { kind: 'yes-no', value: true } },
  }))

  const list = app.init('')
  assert.equal(list.mode, 'list')
  assert.equal(list.list.some(item => item.id === id), false)

  const reopened = app.init(id)
  assert.equal(reopened.type, 'form')
  assert.deepEqual(reopened.answers, { confirmed: { kind: 'yes-no', value: true } })
  assert.equal(Object.hasOwn(reopened.answers, 'details'), false)
})

test('Ctrl+S commits a free-text draft and saves it for reopening without Enter', () => {
  const id = 'form-ctrl-s-draft'
  writeDocument(id, { version: 1, type: 'form', title: 'Form', body: { items: [
    { kind: 'free-text', id: 'note', label: '自由記述' },
    { kind: 'yes-no', id: 'confirm', label: '確認' },
  ] } })
  let state = app.init(id)
  state = reduce(state, '下書きの回答')
  assert.equal(state.draft, '下書きの回答')
  const blockedNavigation = reduce(state, '', { downArrow: true })
  assert.equal(blockedNavigation.selected, 0)
  assert.equal(blockedNavigation.draft, '下書きの回答')
  assert.match(blockedNavigation.error, /Enter/)

  state = reduce(blockedNavigation, 's', { ctrl: true })
  assert.equal(state.error, '')
  assert.equal(state.draft, '')
  assert.equal(state.dirty, false)
  assert.equal(JSON.parse(fs.readFileSync(path.join(diagrams, `${id}.result.json`), 'utf8')).answers.note.value, '下書きの回答')
  assert.equal(app.init(id).answers.note.value, '下書きの回答')
})

test('Ctrl+S refuses invalid free-text drafts without losing draft or saving other answers', () => {
  const id = 'form-invalid-draft'
  writeDocument(id, { version: 1, type: 'form', title: 'Form', body: { items: [
    { kind: 'yes-no', id: 'confirm', label: '確認' },
    { kind: 'free-text', id: 'note', label: '自由記述' },
  ] } })
  let state = app.init(id)
  state = reduce(state, 'y')
  state = reduce(state, '', { downArrow: true })
  state = reduce(state, '   ')
  state = reduce(state, 's', { ctrl: true })
  assert.match(state.error, /入力が空/)
  assert.equal(state.draft, '   ')
  assert.equal(state.answers.confirm.value, true)
  assert.equal(state.dirty, true)
  assert.equal(fs.existsSync(path.join(diagrams, `${id}.result.json`)), false)
})

test('empty multiple-choice selection stays unanswered after save and reload', () => {
  const id = 'form-empty-multiple'
  writeDocument(id, { version: 1, type: 'form', title: 'Form', body: { items: [{ kind: 'multiple-choice', id: 'tags', label: '複数', options: [{ id: 'one', label: '一' }] }] } })
  let state = app.init(id)
  state = reduce(state, '1')
  state = reduce(state, '1')
  assert.deepEqual(state.answers, {})
  state = reduce(state, 's', { ctrl: true })
  assert.equal(state.error, '')
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(diagrams, `${id}.result.json`), 'utf8')).answers, {})
  assert.deepEqual(app.init(id).answers, {})
})

test('free-text accepts q and Escape commits and saves before closing', () => {
  const id = 'form-text-exit'
  writeDocument(id, { version: 1, type: 'form', title: 'Form', body: { items: [
    { kind: 'free-text', id: 'note', label: '自由記述' },
    { kind: 'yes-no', id: 'confirm', label: '確認' },
  ] } })
  let state = app.init(id)
  state = reduce(state, 'q')
  assert.equal(state.draft, 'q')
  state = reduce(state, '日本語')
  assert.equal(state.draft, 'q日本語')
  state = reduce(state, '', { downArrow: true })
  assert.equal(state.selected, 0)
  assert.equal(state.draft, 'q日本語')
  assert.match(state.error, /Enter/)
  assert.equal(reduce(state, '', { escape: true }), null)
  const saved = JSON.parse(fs.readFileSync(path.join(diagrams, `${id}.result.json`), 'utf8'))
  assert.equal(saved.answers.note.value, 'q日本語')
  assert.equal(app.init(id).answers.note.value, 'q日本語')
})

test('form widget rejects corrupt and externally changed results without overwriting them', () => {
  const id = 'form-corrupt'
  writeDocument(id, { version: 1, type: 'form', title: 'Form', body: { items: [{ kind: 'yes-no', id: 'confirm', label: '確認' }] } })
  fs.writeFileSync(path.join(diagrams, `${id}.result.json`), '{')
  const corrupt = app.init(id)
  assert.match(corrupt.error, /corrupt form results/)
  const validId = 'form-conflict'
  writeDocument(validId, { version: 1, type: 'form', title: 'Form', body: { items: [{ kind: 'free-text', id: 'note', label: '自由記述' }] } })
  let state = app.init(validId)
  state = reduce(state, '保留する回答')
  const external = Buffer.from('{"version":1,"answers":{}}')
  fs.writeFileSync(path.join(diagrams, `${validId}.result.json`), external)
  state = reduce(state, 's', { ctrl: true })
  assert.match(state.error, /changed externally/)
  assert.equal(state.answers.note.value, '保留する回答')
  assert.equal(state.dirty, true)
  assert.deepEqual(fs.readFileSync(path.join(diagrams, `${validId}.result.json`)), external)
})

test('registers under the foundation-diagram widget command', () => {
  assert.equal(app.id, 'foundation-diagram')
  assert.equal(app.usage, 'usage: /foundation-diagram [ID ...]')
})

test('no-argument mode lists unanswered diagrams, filters safely, and opens a selection', () => {
  writeTree('needs-review')
  writeTree('answered')
  writeTree('extra-result-fields')
  fs.writeFileSync(reviewPath('answered'), JSON.stringify({ version: 1, marks: { root: 'agree', leaf: 'hold' } }))
  fs.writeFileSync(reviewPath('extra-result-fields'), JSON.stringify({ version: 1, marks: { root: 'agree', leaf: 'hold' }, source: 'external' }))
  const state = app.init('')
  assert.equal(state.mode, 'list')
  assert.deepEqual(state.list.map(item => item.id), ['extra-result-fields', 'form-conflict', 'form-empty-multiple', 'form-invalid-draft', 'needs-review'])
  let filtered = reduce(state, '/')
  for (const char of 'needs-review') filtered = reduce(filtered, char)
  assert.equal(filtered.filter, 'needs-review')
  filtered = reduce(filtered, '\u001b[31m')
  assert.equal(filtered.filter, 'needs-review')
  filtered = reduce(filtered, '', { return: true })
  filtered = reduce(filtered, '', { return: true })
  assert.equal(filtered.mode, 'view')
  assert.equal(filtered.id, 'needs-review')
})

test('multiple IDs create switchable tabs and save to the active diagram', () => {
  writeTree('tab-one')
  writeTree('tab-two')
  const initial = app.init('tab-one tab-two')
  assert.equal(initial.tabs.length, 2)
  let state = reduce(initial, '', { tab: true })
  assert.equal(state.id, 'tab-two')
  state = reduce(state, 'a')
  state = reduce(state, 's')
  assert.deepEqual(JSON.parse(fs.readFileSync(reviewPath('tab-two'), 'utf8')), { version: 1, marks: { root: 'agree' } })
  state = reduce(state, '', { tab: true, shift: true })
  assert.equal(state.id, 'tab-one')
  assert.deepEqual(state.marks, {})
})

test('list filtering accepts q and keeps the selected result in the terminal viewport', () => {
  writeTree('q-filter-diagram')
  let state = app.init('')
  state = reduce(state, '/')
  state = reduce(state, 'q')
  assert.equal(state.filter, 'q')
  assert.equal(state.filtering, true)
  state = reduce(state, '', { return: true })
  assert.equal(state.list.filter(item => `${item.id} ${item.title} ${item.type}`.toLowerCase().includes(state.filter)).length, 1)

  for (let index = 0; index < 20; index++) writeTree(`scroll-item-${String(index).padStart(2, '0')}`)
  state = { ...app.init(''), filter: 'scroll-item-', selected: 0 }
  for (let index = 0; index < 10; index++) state = reduce(state, '', { downArrow: true })
  const rendered = JSON.stringify(app.render({ state, rows: 12, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: 'muted' } } }))
  assert.match(rendered, /› scroll-item-10/)
  assert.match(rendered, /\/ 23/)
})

test('page and wheel keys scroll rendered content without changing diagram selection', () => {
  const nodes = [{ id: 'root', label: 'Root', parent: null }, ...Array.from({ length: 24 }, (_, index) => ({ id: `leaf-${index}`, label: `Leaf ${index}`, parent: 'root' }))]
  writeTree('long-tree', nodes)
  let state = app.init('long-tree')
  const selected = state.selected
  state = reduce(state, '', { wheelDown: true })
  assert.equal(state.scroll, 3)
  state = reduce(state, '', { wheelUp: true })
  assert.equal(state.scroll, 0)
  state = reduce(state, '', { pageDown: true })
  assert.equal(state.scroll, 8)
  assert.equal(state.selected, selected)
  const rendered = app.render({ state, rows: 12, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: 'muted' } } })
  assert.match(JSON.stringify(rendered), /9-15 \/ 27/)
  assert.doesNotMatch(JSON.stringify(rendered), /Leaf 0 /)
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

test('wraps long Japanese flow rows to the dialog width', () => {
  const id = `_${'a'.repeat(79)}`
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({
    version: 1, type: 'flow', title: '幅検証',
    body: {
      nodes: [{ id: 'start', label: '開始'.repeat(80) }, { id: 'end', label: '終了'.repeat(80) }],
      edges: [{ from: 'start', to: 'end', label: '確認'.repeat(80) }],
    },
  }))
  const rendered = app.render({ state: app.init(id), t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: 'muted' } } })
  const lines = rendered.children[0].children.flat(Infinity)
    .filter(child => child && child.type === 'Text')
    .map(child => child.children[0])
  assert.ok(lines.some(line => line.includes('開始')))
  assert.ok(lines.some(line => line.includes('確認')))
  for (const line of lines) assert.ok(displayWidth(line) <= 80, `${displayWidth(line)} columns: ${line}`)
})

test('rejects control characters in flow node and edge text', () => {
  for (const [id, title, nodeLabel, edgeLabel, error] of [
    ['control-title', '\u001b[31mTitle', 'Safe', null, /invalid flow document/],
    ['control-node', 'Safe title', '\u001b[31mX', null, /invalid flow node/],
    ['control-edge', 'Safe title', 'Safe', '\u001b[31mX', /invalid flow edge/],
  ]) {
    fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({
      version: 1, type: 'flow', title: title,
      body: { nodes: [{ id: 'start', label: nodeLabel }, { id: 'end', label: 'End' }], edges: [{ from: 'start', to: 'end', label: edgeLabel }] },
    }))
    assert.match(app.init(id).error, error)
  }
})

function displayWidth(value) {
  return [...value].reduce((width, character) => {
    const point = character.codePointAt(0)
    return width + (point >= 0x1100 && (point <= 0x115f || point === 0x2329 || point === 0x232a || (point >= 0x2e80 && point <= 0xa4cf) || (point >= 0xac00 && point <= 0xd7a3) || (point >= 0xf900 && point <= 0xfaff) || (point >= 0xfe10 && point <= 0xfe6f) || (point >= 0xff00 && point <= 0xff60) || (point >= 0xffe0 && point <= 0xffe6) || (point >= 0x1f300 && point <= 0x1faff) || (point >= 0x20000 && point <= 0x3fffd)) ? 2 : 1)
  }, 0)
}

function writeTree(id, nodes = [{ id: 'root', label: 'Root', parent: null }, { id: 'leaf', label: 'Leaf', parent: 'root' }]) {
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'tree', title: 'Test tree', body: { nodes } }))
}

function writeDocument(id, document) {
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify(document))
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

test('quadrant widget displays CLI spatial output and passes the requested diagram id', () => {
  const id = 'quadrant-widget'
  fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'quadrant', title: '優先度', body: { x_label: '効果', y_label: '緊急度', points: [{ id: 'a', label: '対応', x: 4, y: -2 }] } }))
  const state = app.init(id)
  assert.equal(state.type, 'quadrant')
  const rendered = JSON.stringify(app.render({ state, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } }))
  assert.match(rendered, /100 │ 0 ─ 1/)
  assert.match(rendered, /-100 │ 2 ─ 3/)
  assert.match(rendered, /\[北東\] \(40, 50\)/)
  assert.doesNotMatch(rendered, /upper-left|左上 \(x</)
  assert.deepEqual(fs.readFileSync(process.env.FOUNDATION_TEST_ARGS, 'utf8').trim().split('\n'), ['diagram', 'quadrant', 'render', id, '--width', '80'])
  assert.equal(fs.readFileSync(process.env.FOUNDATION_TEST_HOME, 'utf8').trim(), root)
  assert.equal(state.plotLines.some(line => line.includes('\r')), false)
  assert.equal(reduce(state, ' '), state)
})

test('quadrant subprocess receives the widget fallback home when HERMES_HOME is unset', () => {
  const fallbackHome = path.join(root, 'fallback')
  const home = path.join(fallbackHome, '.hermes')
  const id = 'quadrant-fallback-home'
  const fallbackDiagrams = path.join(home, 'plugin-data/foundation/diagrams')
  fs.mkdirSync(fallbackDiagrams, { recursive: true })
  fs.writeFileSync(path.join(fallbackDiagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'quadrant', title: '優先度', body: { x_label: '効果', y_label: '緊急度', points: [] } }))
  const previousHome = process.env.HOME
  const previousHermesHome = process.env.HERMES_HOME
  process.env.HOME = fallbackHome
  delete process.env.HERMES_HOME
  try {
    const state = app.init(id)
    assert.equal(state.error, '')
    assert.equal(state.home, home)
    assert.equal(fs.readFileSync(process.env.FOUNDATION_TEST_HOME, 'utf8').trim(), home)
  } finally {
    process.env.HOME = previousHome
    if (previousHermesHome === undefined) delete process.env.HERMES_HOME
    else process.env.HERMES_HOME = previousHermesHome
  }
})

test('checklist and quadrant text is clipped by display cells at grapheme boundaries', () => {
  const long = '界e\u0301'.repeat(500)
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

test('sequence and timeline render their validated events in stored order and navigate read-only', () => {
  const sequenceId = 'sequence-widget'
  writeDocument(sequenceId, { version: 1, type: 'sequence', title: '注文の流れ', body: { participants: ['利用者', 'API'], events: [
    { id: 'send', from: '利用者', to: 'API', message: '注文する' },
    { id: 'reply', from: 'API', to: '利用者', message: '受付済み' },
  ] } })
  let sequence = app.init(sequenceId)
  assert.equal(sequence.error, '')
  assert.equal(sequence.type, 'sequence')
  assert.equal(reduce(sequence, '', { downArrow: true }).selected, 1)
  const sequenceView = JSON.stringify(app.render({ state: sequence, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } }))
  assert.ok(sequenceView.indexOf('注文する') < sequenceView.indexOf('受付済み'))
  assert.match(sequenceView, /利用者 → API/)
  assert.equal(reduce(sequence, 'a').dirty, undefined)

  const timelineId = 'timeline-widget'
  writeDocument(timelineId, { version: 1, type: 'timeline', title: '出来事', body: { events: [
    { id: 'first', date: '2024-01', label: '開始' },
    { id: 'second', date: '2024-02', label: '完了' },
  ] } })
  const timeline = app.init(timelineId)
  assert.equal(timeline.error, '')
  assert.equal(timeline.type, 'timeline')
  const timelineView = JSON.stringify(app.render({ state: timeline, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } }))
  assert.ok(timelineView.indexOf('2024-01') < timelineView.indexOf('2024-02'))
  assert.match(timelineView, /2024-01 \| 開始/)
})

test('invalid event diagrams are rejected without altering tree review behavior', () => {
  const id = 'timeline-invalid-order'
  writeDocument(id, { version: 1, type: 'timeline', title: 'Invalid', body: { events: [
    { id: 'later', date: '2024-02', label: '後' },
    { id: 'earlier', date: '2024-01', label: '前' },
  ] } })
  const invalid = app.init(id)
  assert.match(invalid.error, /invalid timeline event order or content/)
  assert.match(JSON.stringify(app.render({ state: invalid, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } })), /読み込めない/)

  writeDocument(id, { version: 1, type: 'timeline', title: 'Invalid', body: { events: [
    { id: 'large-japanese', date: '2024-01', label: '日'.repeat(1400) },
  ] } })
  assert.match(app.init(id).error, /invalid timeline event order or content/)

  const treeId = 'tree-regression-after-event-support'
  writeTree(treeId)
  const treeState = app.init(treeId)
  assert.equal(treeState.type, 'tree')
  assert.equal(reduce(treeState, 'a').marks.root, 'agree')
})

test('numeric widget renders through SDK charts and validates schema like the CLI', () => {
  const examples = [
    ['bar', [{ id: 'neg', label: '負値', value: -5 }, { id: 'zero', label: '零', value: 0 }, { id: 'pos', label: '正値', value: 5 }], 'hbars'],
    ['trend', [{ id: 'later', label: '後', value: 8 }, { id: 'earlier', label: '前', value: -2 }], 'sparkline'],
    ['gauge', [{ id: 'one', label: '達成率', value: 0 }], 'gauge'],
  ]
  for (const [kind, points, primitive] of examples) {
    const id = `numeric-${kind}`
    fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify({ version: 1, type: 'numeric', title: '数値', body: { kind, min: -10, max: 10, unit: '件', points } }))
    const state = app.init(id)
    assert.equal(state.error, '')
    assert.equal(state.type, 'numeric')
    const previousCalls = chartCalls.length
    const view = JSON.stringify(app.render({ state, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: '' } } }))
    assert.match(view, new RegExp(kind))
    assert.ok(chartCalls.slice(previousCalls).some(([name]) => name === primitive), `${kind} must call sdk.${primitive}`)
    if (kind === 'bar') for (const value of ['負値', '零', '正値', '0件', 'H']) assert.match(view, new RegExp(value))
    if (kind === 'trend') {
      assert.ok(view.indexOf('後:') < view.indexOf('前:'))
      const spark = chartCalls.slice(previousCalls).find(([name]) => name === 'sparkline')
      assert.deepEqual(spark, ['sparkline', [0, 100, 75.1, 37.6], 4])
      assert.match(view, /▇▄/)
    }
    if (kind === 'gauge') assert.match(view, /達成率.*G/)
  }

  const extreme = 'numeric-extreme-trend'
  fs.writeFileSync(path.join(diagrams, `${extreme}.json`), JSON.stringify({ version: 1, type: 'numeric', title: '極値', body: { kind: 'trend', min: -1e308, max: 1e308, unit: '件', points: [{ id: 'low', label: '低', value: -1e308 }, { id: 'middle', label: '中', value: 0 }, { id: 'high', label: '高', value: 1e308 }] } }))
  const extremeState = app.init(extreme)
  assert.equal(extremeState.error, '')
  const previousCalls = chartCalls.length
  const extremeView = JSON.stringify(app.render({ state: extremeState, t: { color: { label: '', error: 'error', primary: 'primary', text: 'text', muted: '' } } }))
  const spark = chartCalls.slice(previousCalls).find(([name]) => name === 'sparkline')
  assert.deepEqual(spark, ['sparkline', [0, 100, 0.1, 50.1, 87.6], 5])
  assert.match(extremeView, /▁▅█/)

  for (const [id, change] of [
    ['numeric-empty-unit', body => { body.unit = '' }],
    ['numeric-unknown-body', body => { body.extra = true }],
    ['numeric-unknown-point', body => { body.points[0].extra = true }],
    ['numeric-unknown-document', (body, doc) => { doc.extra = true }],
  ]) {
    const doc = { version: 1, type: 'numeric', title: '検証', body: { kind: 'gauge', min: 0, max: 1, unit: '%', points: [{ id: 'one', label: '値', value: 0.5 }] } }
    change(doc.body, doc)
    fs.writeFileSync(path.join(diagrams, `${id}.json`), JSON.stringify(doc))
    assert.match(app.init(id).error, /invalid (numeric|unit)/)
  }
  fs.writeFileSync(path.join(diagrams, 'numeric-float-version.json'), '{"version":1.5,"type":"numeric","title":"検証","body":{"kind":"gauge","min":0,"max":1,"unit":"%","points":[]}}')
  assert.match(app.init('numeric-float-version').error, /invalid diagram document/)
  fs.writeFileSync(path.join(diagrams, 'numeric-integral-float-version.json'), '{"version":1.0,"type":"numeric","title":"検証","body":{"kind":"gauge","min":0,"max":1,"unit":"%","points":[]}}')
  assert.equal(app.init('numeric-integral-float-version').error, '')

  const multibyteTitle = { version: 1, type: 'numeric', title: '日'.repeat(1366), body: { kind: 'gauge', min: 0, max: 1, unit: '%', points: [] } }
  fs.writeFileSync(path.join(diagrams, 'numeric-oversized-utf8-title.json'), JSON.stringify(multibyteTitle))
  assert.match(app.init('numeric-oversized-utf8-title').error, /invalid title/)
  const boundaryTitle = { ...multibyteTitle, title: '日'.repeat(1365) }
  fs.writeFileSync(path.join(diagrams, 'numeric-boundary-utf8-title.json'), JSON.stringify(boundaryTitle))
  assert.equal(app.init('numeric-boundary-utf8-title').error, '')
})
test('table widget loads CLI-shaped documents and wraps every Japanese cell without clipping', () => {
  const id = 'table-widget'
  const long = '日本語の長い比較項目'.repeat(16)
  writeDocument(id, { version: 1, type: 'table', title: '比較表'.repeat(16), body: {
    columns: [{ id: 'price', label: '料金' }, { id: 'feature', label: '機能詳細' }],
    rows: [{ id: 'alpha', label: '案A', cells: ['無料', long] }, { id: 'beta', label: '案B', cells: ['', '互換性あり'] }],
  } })
  const state = app.init(id)
  assert.equal(state.error, '')
  assert.equal(state.type, 'table')
  assert.equal(state.rows.length, 2)
  const output = app.render({ state, t: { color: { label: '', error: 'error', primary: '', text: '', muted: '' } } })
  const lines = []
  const visit = value => {
    if (!value || typeof value !== 'object') return
    if (value.type === 'Text') lines.push(value.children.join(''))
    value.children?.forEach(visit)
  }
  visit(output)
  const width = text => [...text].reduce((cells, character) => cells + (/\p{Mark}/u.test(character) ? 0 : /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe10-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1faff}]/u.test(character) ? 2 : 1), 0)
  assert.ok(lines.every(line => width(line) <= 80), lines.join('\n'))
  const cellLines = lines.slice(lines.findIndex(line => line.includes('機能詳細:')))
  assert.ok(cellLines.map(line => line.replace(/^\s+/, '')).join('').includes(long))
  assert.ok(lines.some(line => line.includes('料金: 無料')))
  assert.ok(lines.some(line => line.includes('機能詳細:')))
  assert.equal(reduce(state, 'x'), state)
  assert.equal(reduce(state, '', { downArrow: true }).selected, 1)
  assert.equal(reduce(state, '', { wheelDown: true }).selected, 0)

  const invalidDocuments = [
    { title: '不整合✔', cells: ['ok', '日本語'] },
    { title: '不整合⚠', cells: ['ok', '日本語'] },
    { title: '不整合', cells: ['✔', '日本語'] },
    { title: '不整合', cells: ['ok', '⚠'] },
  ]
  for (const [index, invalid] of invalidDocuments.entries()) {
    const invalidId = `${id}-ambiguous-${index}`
    writeDocument(invalidId, { version: 1, type: 'table', title: invalid.title, body: {
      columns: [{ id: 'a', label: 'A' }, { id: 'b', label: 'B' }], rows: [{ id: 'x', label: 'X', cells: invalid.cells }],
    } })
    assert.match(app.init(invalidId).error, /invalid table (document|row)/)
  }

  writeDocument(`${id}-invalid`, { version: 1, type: 'table', title: '不整合', body: {
    columns: [{ id: 'a', label: 'A' }, { id: 'b', label: 'B' }], rows: [{ id: 'x', label: 'X', cells: ['only one'] }],
  } })
  assert.match(app.init(`${id}-invalid`).error, /invalid table row/)
})

test('sequence and timeline wrap fullwidth and long event fields without loss or overflow', () => {
  const long = '長いメッセージ'.repeat(14)
  const colors = { label: '', error: 'error', primary: '', text: '', muted: '' }
  const getLines = state => {
    const lines = []
    const visit = value => {
      if (!value || typeof value !== 'object') return
      if (value.type === 'Text') lines.push(value.children.join(''))
      value.children?.forEach(visit)
    }
    visit(app.render({ state, t: { color: colors } }))
    return lines
  }
  const width = text => [...text].reduce((cells, character) => cells + (/\p{Mark}/u.test(character) ? 0 : /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe10-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1faff}]/u.test(character) ? 2 : 1), 0)
  writeDocument('sequence-long', { version: 1, type: 'sequence', title: long, body: { participants: [long, 'API'], events: [{ id: 'msg', from: long, to: 'API', message: long }] } })
  const sequenceLines = getLines(app.init('sequence-long'))
  assert.ok(sequenceLines.every(line => width(line) <= 80), sequenceLines.join('\n'))
  assert.ok(sequenceLines.join('').includes(long))
  writeDocument('timeline-long', { version: 1, type: 'timeline', title: long, body: { events: [{ id: 'event', date: '2024-01', label: long }] } })
  const timelineLines = getLines(app.init('timeline-long'))
  assert.ok(timelineLines.every(line => width(line) <= 80), timelineLines.join('\n'))
  assert.ok(timelineLines.join('').includes(long))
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
