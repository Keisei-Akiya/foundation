// Managed by foundation. Do not edit this copy.
// File reads inside widgets and Esc delivery during IME composition remain unverified on the real TUI.
// The widget keeps edits in memory until an explicit save.
export default function register(sdk) {
  const { Text, Dialog, defineWidgetApp, h, gauge, hbars, sparkline } = sdk
  const fs = globalThis.process?.getBuiltinModule?.('node:fs')
  const path = globalThis.process?.getBuiltinModule?.('node:path')
  const childProcess = globalThis.process?.getBuiltinModule?.('node:child_process')

  function renderQuadrant(id, home) {
    if (!childProcess || !path) throw new Error('quadrant CLI is unavailable')
    const installedBinary = path.join(home, 'bin', 'foundation')
    const binary = globalThis.process.env.FOUNDATION_BIN || (fs.existsSync(installedBinary) ? installedBinary : 'foundation')
    const result = childProcess.spawnSync(binary, ['diagram', 'quadrant', 'render', id, '--width', '80'], {
      encoding: 'utf8',
      timeout: 5000,
      maxBuffer: 1024 * 1024,
      env: { ...globalThis.process.env, HERMES_HOME: home },
    })
    if (result.error || result.status !== 0) {
      const reason = result.error?.message || result.stderr?.trim() || `exit status ${result.status}`
      throw new Error(`quadrant CLI render failed: ${reason}`)
    }
    return result.stdout.trimEnd().split(/\r\n|\n|\r/u)
  }

  function storage(id) {
    if (!fs || !path) throw new Error('node filesystem modules are unavailable')
    const home = path.resolve(globalThis.process.env.HERMES_HOME || `${globalThis.process.env.HOME}/.hermes`)
    const dir = path.join(home, 'plugin-data', 'foundation', 'diagrams')
    const components = home.split(path.sep).filter(Boolean)
    let current = path.parse(home).root
    for (const part of [...components, 'plugin-data', 'foundation', 'diagrams']) {
      current = path.join(current, part)
      const stat = fs.lstatSync(current)
      if (stat.isSymbolicLink() || !stat.isDirectory()) throw new Error('unsafe diagram storage directory')
    }
    return { home, dir, tree: path.join(dir, `${id}.json`), result: path.join(dir, `${id}.result.json`), review: path.join(dir, `${id}.review.json`), checklist: path.join(dir, `${id}.checklist.json`) }
  }

  function regularFile(file, missingAllowed = false) {
    try {
      const stat = fs.lstatSync(file)
      if (stat.isSymbolicLink() || !stat.isFile()) throw new Error('unsafe file destination')
      return fs.readFileSync(file)
    } catch (error) {
      if (missingAllowed && error.code === 'ENOENT') return null
      throw error
    }
  }

  function validTree(tree) {
    if (tree.version !== 1 || tree.type !== 'tree' || typeof tree.title !== 'string' || !tree.title.trim() || tree.title.length > 4096 || !tree.body || !Array.isArray(tree.body.nodes) || tree.body.nodes.length === 0 || tree.body.nodes.length > 1000) throw new Error('invalid logic tree document')
    const nodes = tree.body.nodes
    const byId = new Map()
    for (const node of nodes) {
      if (!node || typeof node.id !== 'string' || node.id.length === 0 || node.id.length > 128 || /[\u0000-\u001f\u007f-\u009f]/u.test(node.id) || typeof node.label !== 'string' || !node.label.trim() || node.label.length > 4096 || !(node.parent === null || typeof node.parent === 'string')) throw new Error('invalid logic tree node')
      if (byId.has(node.id)) throw new Error(`duplicate node id: ${node.id}`)
      byId.set(node.id, node)
    }
    const roots = nodes.filter(node => node.parent === null)
    if (roots.length !== 1) throw new Error('logic tree must have exactly one root')
    for (const node of nodes) if (node.parent !== null && !byId.has(node.parent)) throw new Error(`parent does not exist: ${node.id} -> ${node.parent}`)
    for (const node of nodes) {
      let cursor = node
      const visited = new Set()
      let depth = 0
      while (cursor) {
        if (visited.has(cursor.id)) throw new Error(`cycle detected at node ${cursor.id}`)
        visited.add(cursor.id)
        if (++depth > 64) throw new Error('tree depth limit exceeded (max 64)')
        cursor = cursor.parent === null ? null : byId.get(cursor.parent)
      }
    }
    return nodes
  }

  function hasControlCharacters(value) {
    return /[\u0000-\u001f\u007f-\u009f]/u.test(value)
  }

  function displayWidth(value) {
    return [...value].reduce((width, character) => {
      const point = character.codePointAt(0)
      if (point === 0x200d || point === 0 || point < 32 || (point >= 0x7f && point < 0xa0) || /\p{Mark}/u.test(character)) return width
      return width + ((point >= 0x1100 && (
        point <= 0x115f || point === 0x2329 || point === 0x232a ||
        (point >= 0x2e80 && point <= 0xa4cf) || (point >= 0xac00 && point <= 0xd7a3) ||
        (point >= 0xf900 && point <= 0xfaff) || (point >= 0xfe10 && point <= 0xfe6f) ||
        (point >= 0xff00 && point <= 0xff60) || (point >= 0xffe0 && point <= 0xffe6) ||
        (point >= 0x1f300 && point <= 0x1faff) || (point >= 0x20000 && point <= 0x3fffd)
      )) ? 2 : 1)
    }, 0)
  }

  function wrapText(value, prefix, maxWidth = 80) {
    const segments = [...new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(value)].map(entry => entry.segment)
    const prefixWidth = displayWidth(prefix)
    const lines = []
    let line = prefix
    let width = prefixWidth
    for (const segment of segments) {
      const segmentWidth = displayWidth(segment)
      if (width + segmentWidth > maxWidth && width > prefixWidth) {
        lines.push(line)
        line = ' '.repeat(prefixWidth)
        width = prefixWidth
      }
      line += segment
      width += segmentWidth
    }
    lines.push(line)
    return lines
  }

  function validFlow(flow) {
    if (flow.version !== 1 || flow.type !== 'flow' || typeof flow.title !== 'string' || !flow.title.trim() || flow.title.length > 4096 || hasControlCharacters(flow.title) || !flow.body || !Array.isArray(flow.body.nodes) || flow.body.nodes.length === 0 || flow.body.nodes.length > 1000 || !Array.isArray(flow.body.edges) || flow.body.edges.length > 4000) throw new Error('invalid flow document')
    const ids = new Set()
    for (const node of flow.body.nodes) {
      if (!node || typeof node.id !== 'string' || node.id.length === 0 || node.id.length > 128 || hasControlCharacters(node.id) || typeof node.label !== 'string' || !node.label.trim() || node.label.length > 4096 || hasControlCharacters(node.label) || ids.has(node.id)) throw new Error('invalid flow node')
      ids.add(node.id)
    }
    for (const edge of flow.body.edges) {
      if (!edge || !ids.has(edge.from) || !ids.has(edge.to) || edge.from === edge.to || (edge.label !== null && edge.label !== undefined && (typeof edge.label !== 'string' || edge.label.length > 4096 || hasControlCharacters(edge.label)))) throw new Error('invalid flow edge')
    }
    return { nodes: flow.body.nodes, edges: flow.body.edges }
  }

  function validEventText(value) {
    return typeof value === 'string' && value.trim().length > 0 && Buffer.byteLength(value, 'utf8') <= 4096 && !/[\u0000-\u001f\u007f-\u009f✔⚠]/u.test(value)
  }

  function hasAmbiguousWidthGlyph(value) {
    return /[✔⚠]/u.test(value)
  }

  function validTable(document) {
    const { body } = document
    if (document.version !== 1 || !body || Object.keys(document).some(key => !['version', 'type', 'title', 'body'].includes(key)) || Object.keys(body).some(key => !['columns', 'rows'].includes(key)) || typeof document.title !== 'string' || !document.title.trim() || Buffer.byteLength(document.title, 'utf8') > 4096 || hasControlCharacters(document.title) || hasAmbiguousWidthGlyph(document.title) || !Array.isArray(body.columns) || body.columns.length === 0 || body.columns.length > 1000 || !Array.isArray(body.rows) || body.rows.length > 1000) throw new Error('invalid table document')
    const columnIds = new Set()
    for (const column of body.columns) {
      if (!column || Object.keys(column).some(key => !['id', 'label'].includes(key)) || !validEventText(column.id) || !validEventText(column.label) || columnIds.has(column.id)) throw new Error('invalid table column')
      columnIds.add(column.id)
    }
    const rowIds = new Set()
    for (const row of body.rows) {
      if (!row || Object.keys(row).some(key => !['id', 'label', 'cells'].includes(key)) || !validEventText(row.id) || !validEventText(row.label) || rowIds.has(row.id) || !Array.isArray(row.cells) || row.cells.length !== body.columns.length || row.cells.some(cell => typeof cell !== 'string' || Buffer.byteLength(cell, 'utf8') > 4096 || hasControlCharacters(cell) || hasAmbiguousWidthGlyph(cell))) throw new Error('invalid table row')
      rowIds.add(row.id)
    }
    return { columns: body.columns, rows: body.rows }
  }

  function validEventDocument(document) {
    const sequence = document?.type === 'sequence'
    const timeline = document?.type === 'timeline'
    const documentKeys = ['version', 'type', 'title', 'body']
    const bodyKeys = sequence ? ['participants', 'events'] : ['events']
    if (document?.version !== 1 || (!sequence && !timeline) || Object.keys(document).some(key => !documentKeys.includes(key)) || !validEventText(document.title) || !document.body || Object.keys(document.body).some(key => !bodyKeys.includes(key))) throw new Error('invalid sequence or timeline document')
    const events = document.body.events
    if (!Array.isArray(events) || events.length > 1000) throw new Error('invalid diagram events')
    const ids = new Set()
    if (sequence) {
      const participants = document.body.participants
      if (!Array.isArray(participants) || participants.length === 0 || participants.length > 1000 || participants.some(name => !validEventText(name)) || new Set(participants).size !== participants.length) throw new Error('invalid sequence participants')
      for (const event of events) {
        if (!event || !validEventText(event.id) || !validEventText(event.from) || !validEventText(event.to) || !participants.includes(event.from) || !participants.includes(event.to) || event.from === event.to || !validEventText(event.message) || ids.has(event.id)) throw new Error('invalid sequence event')
        ids.add(event.id)
      }
    } else {
      let previousDate = ''
      for (const event of events) {
        if (!event || !validEventText(event.id) || !validEventText(event.date) || !validEventText(event.label) || ids.has(event.id) || (previousDate && previousDate > event.date)) throw new Error('invalid timeline event order or content')
        ids.add(event.id)
        previousDate = event.date
      }
    }
    return document
  }

  function validText(value, name) {
    if (typeof value !== 'string' || !value.trim() || Buffer.byteLength(value, 'utf8') > 4096 || /[\u0000-\u001f\u007f-\u009f]/u.test(value)) throw new Error(`invalid ${name}`)
  }

  function validId(value, name) {
    if (typeof value !== 'string' || !/^[A-Za-z0-9_-]{1,80}$/.test(value)) throw new Error(`invalid ${name}`)
  }

  function clipDisplay(text, maxWidth) {
    if (displayWidth(text) <= maxWidth) return text
    const segmenter = new Intl.Segmenter(undefined, { granularity: 'grapheme' })
    let result = ''
    let used = 0
    for (const { segment } of segmenter.segment(text)) {
      const width = displayWidth(segment)
      if (used + width > maxWidth - 1) break
      result += segment
      used += width
    }
    return `${result}…`
  }

  function validDocument(doc) {
    if (!doc || !Number.isInteger(doc.version) || doc.version !== 1 || typeof doc.type !== 'string' || !doc.body) throw new Error('invalid diagram document')
    validText(doc.title, 'title')
    if (doc.type === 'form') {
      if (Object.keys(doc).some(key => !['version', 'type', 'title', 'body'].includes(key)) || Object.keys(doc.body).some(key => key !== 'items') || !Array.isArray(doc.body.items) || doc.body.items.length > 1000) throw new Error('invalid form document')
      const ids = new Set()
      for (const item of doc.body.items) {
        validId(item?.id, 'item id')
        validText(item.label, 'item label')
        const itemKeys = ['id', 'label', 'kind', ...(['single-choice', 'multiple-choice'].includes(item.kind) ? ['options'] : [])]
        if (ids.has(item.id) || !['single-choice', 'multiple-choice', 'yes-no', 'free-text'].includes(item.kind) || Object.keys(item).some(key => !itemKeys.includes(key)) || itemKeys.some(key => !Object.hasOwn(item, key))) throw new Error('invalid form item')
        ids.add(item.id)
        if (['single-choice', 'multiple-choice'].includes(item.kind)) {
          if (!Array.isArray(item.options) || !item.options.length || item.options.length > 9) throw new Error('invalid form options')
          const optionIds = new Set()
          for (const option of item.options) {
            validId(option?.id, 'option id')
            validText(option.label, 'option label')
            if (Object.keys(option).some(key => !['id', 'label'].includes(key))) throw new Error('invalid form option')
            if (optionIds.has(option.id)) throw new Error('duplicate form option id')
            optionIds.add(option.id)
          }
        } else if (Object.hasOwn(item, 'options')) throw new Error('unexpected form options')
      }
      return { type: 'form', items: doc.body.items }
    }
    if (doc.type === 'tree') return { type: 'tree', nodes: validTree(doc) }
    if (doc.type === 'quadrant') {
      validText(doc.body.x_label, 'x-axis label')
      validText(doc.body.y_label, 'y-axis label')
      if (!Array.isArray(doc.body.points) || doc.body.points.length > 1000) throw new Error('invalid quadrant document')
      const ids = new Set()
      for (const point of doc.body.points) {
        validId(point?.id, 'point id')
        validText(point.label, 'point label')
        if (!Number.isInteger(point.x) || point.x < -100 || point.x > 100 || !Number.isInteger(point.y) || point.y < -100 || point.y > 100) throw new Error('invalid quadrant coordinate')
        if (ids.has(point.id)) throw new Error(`duplicate point id: ${point.id}`)
        ids.add(point.id)
      }
      return { type: 'quadrant', points: doc.body.points, xLabel: doc.body.x_label, yLabel: doc.body.y_label }
    }
    if (doc.type === 'numeric') {
      const exactKeys = (value, keys) => value && typeof value === 'object' && !Array.isArray(value) && Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key))
      if (!exactKeys(doc, ['version', 'type', 'title', 'body']) || !exactKeys(doc.body, ['kind', 'min', 'max', 'unit', 'points'])) throw new Error('invalid numeric diagram')
      const { kind, min, max, unit, points } = doc.body
      if (!['bar', 'trend', 'gauge'].includes(kind) || !Number.isFinite(min) || !Number.isFinite(max) || min >= max || !Array.isArray(points) || points.length > 1000 || (kind === 'gauge' && points.length > 1)) throw new Error('invalid numeric diagram')
      validText(unit, 'unit')
      const ids = new Set()
      for (const point of points) {
        if (!exactKeys(point, ['id', 'label', 'value'])) throw new Error('invalid numeric point')
        validId(point.id, 'point id'); validText(point.label, 'point label')
        if (typeof point.value !== 'number' || !Number.isFinite(point.value) || point.value < min || point.value > max || ids.has(point.id)) throw new Error('invalid numeric point')
        ids.add(point.id)
      }
      return { type: 'numeric', kind, min, max, unit, points }
    }
    if (doc.type === 'checklist') {
      if (!Array.isArray(doc.body.items) || doc.body.items.length > 1000) throw new Error('invalid checklist document')
      const ids = new Set()
      for (const item of doc.body.items) {
        validId(item?.id, 'item id')
        validText(item.label, 'item label')
        if (ids.has(item.id)) throw new Error(`duplicate item id: ${item.id}`)
        ids.add(item.id)
      }
      return { type: 'checklist', items: doc.body.items }
    }
    throw new Error(`unsupported diagram type: ${doc.type}`)
  }

  function parseFormResult(bytes, items) {
    if (bytes === null) return { answers: {}, snapshot: null }
    let result
    try { result = JSON.parse(bytes.toString('utf8')) } catch { throw new Error('corrupt form results') }
    const ids = new Map(items.map(item => [item.id, item]))
    if (!result || result.version !== 1 || !result.answers || typeof result.answers !== 'object' || Array.isArray(result.answers) || Object.keys(result).some(key => !['version', 'answers'].includes(key))) throw new Error('corrupt form results')
    for (const [id, answer] of Object.entries(result.answers)) {
      const item = ids.get(id)
      if (!item || !answer || Object.keys(answer).some(key => !['kind', 'value'].includes(key)) || answer.kind !== item.kind) throw new Error('corrupt form results')
      if (item.kind === 'single-choice' && (!item.options.some(option => option.id === answer.value))) throw new Error('corrupt form results')
      if (item.kind === 'multiple-choice' && (!Array.isArray(answer.value) || !answer.value.length || new Set(answer.value).size !== answer.value.length || answer.value.some(value => !item.options.some(option => option.id === value)))) throw new Error('corrupt form results')
      if (item.kind === 'yes-no' && typeof answer.value !== 'boolean') throw new Error('corrupt form results')
      if (item.kind === 'free-text' && (typeof answer.value !== 'string' || !answer.value.trim() || Buffer.byteLength(answer.value, 'utf8') > 4096 || hasControlCharacters(answer.value))) throw new Error('corrupt form results')
    }
    return { answers: { ...result.answers }, snapshot: bytes.toString('base64') }
  }

  function parseChecklist(bytes) {
    if (bytes === null) return { checks: {}, snapshot: null }
    let state
    try { state = JSON.parse(bytes.toString('utf8')) } catch { throw new Error('corrupt checklist state') }
    if (!state || state.version !== 1 || !state.checks || typeof state.checks !== 'object' || Array.isArray(state.checks) || Object.entries(state.checks).some(([id, value]) => !/^[A-Za-z0-9_-]{1,80}$/.test(id) || typeof value !== 'boolean')) throw new Error('corrupt checklist state')
    return { checks: { ...state.checks }, snapshot: bytes.toString('base64') }
  }

  function parseReview(bytes, ids) {
    if (bytes === null) return { marks: {}, snapshot: null }
    const review = JSON.parse(bytes.toString('utf8'))
    if (!review || review.version !== 1 || !review.marks || typeof review.marks !== 'object' || Array.isArray(review.marks) || Object.values(review.marks).some(mark => !['agree', 'object', 'hold'].includes(mark))) throw new Error('invalid review result')
    return { marks: Object.fromEntries(Object.entries(review.marks).filter(([id]) => ids.has(id))), snapshot: bytes.toString('base64') }
  }

  function assertTreeUnchanged(file, snapshot) {
    try {
      const bytes = regularFile(file)
      if (bytes.toString('base64') !== snapshot) throw new Error('changed')
      validTree(JSON.parse(bytes.toString('utf8')))
    } catch {
      throw new Error('logic tree changed externally; reload before saving')
    }
  }

  function assertDocumentUnchanged(file, snapshot, type) {
    try {
      const bytes = regularFile(file)
      if (bytes.toString('base64') !== snapshot) throw new Error('changed')
      const doc = JSON.parse(bytes.toString('utf8'))
      if (validDocument(doc).type !== type) throw new Error('changed type')
    } catch {
      throw new Error(`${type} diagram changed externally; reload before saving`)
    }
  }

  function loadDiagram(arg, ignoreAnswers = false) {
    const id = arg.trim()
    if (!/^[A-Za-z0-9_-]{1,80}$/.test(id)) {
      return { id, error: 'usage: /foundation-diagram <ID>', type: '', nodes: [], marks: {}, items: [], checks: {}, points: [], selected: 0, collapsed: [], dirty: false }
    }
    try {
      const files = storage(id)
      const treeBytes = regularFile(files.tree)
      const document = JSON.parse(treeBytes.toString('utf8'))
      if (document?.type === 'sequence' || document?.type === 'timeline') {
        validEventDocument(document)
        return { id, type: document.type, title: document.title, participants: document.body.participants || [], events: document.type === 'timeline' ? [...document.body.events].sort((a, b) => a.date.localeCompare(b.date) || a.id.localeCompare(b.id)) : document.body.events, selected: 0, error: '' }
      }
      if (document?.type === 'table') {
        const { columns, rows } = validTable(document)
        return { id, type: 'table', title: document.title, columns, rows, selected: 0, error: '' }
      }
      if (document.type === 'flow') {
        const { nodes, edges } = validFlow(document)
        return { id, home: files.home, type: 'flow', nodes, edges, treeSnapshot: treeBytes.toString('base64'), marks: {}, selected: 0, collapsed: [], dirty: false, error: '' }
      }
      const shape = validDocument(document)
      if (shape.type === 'form') {
        const parsed = parseFormResult(regularFile(files.result, true), shape.items)
        return { id, home: files.home, type: 'form', title: document.title, items: shape.items, answers: parsed.answers, resultSnapshot: parsed.snapshot, treeSnapshot: treeBytes.toString('base64'), selected: 0, draft: '', dirty: false, error: '' }
      }
      if (shape.type === 'tree') {
        const parsedReview = ignoreAnswers ? { marks: {}, snapshot: null } : parseReview(regularFile(files.review, true), new Set(shape.nodes.map(node => node.id)))
        return { id, home: files.home, type: 'tree', title: document.title, nodes: shape.nodes, treeSnapshot: treeBytes.toString('base64'), marks: parsedReview.marks, reviewSnapshot: parsedReview.snapshot, selected: 0, collapsed: [], dirty: false, error: '' }
      }
      if (shape.type === 'numeric') return { id, home: files.home, type: 'numeric', title: document.title, kind: shape.kind, min: shape.min, max: shape.max, unit: shape.unit, points: shape.points, documentSnapshot: treeBytes.toString('base64'), selected: 0, error: '' }
      if (shape.type === 'quadrant') return { id, home: files.home, type: shape.type, title: document.title, points: shape.points, xLabel: shape.xLabel, yLabel: shape.yLabel, plotLines: renderQuadrant(id, files.home), documentSnapshot: treeBytes.toString('base64'), selected: 0, dirty: false, error: '' }
      const parsed = ignoreAnswers ? { checks: {}, snapshot: null } : parseChecklist(regularFile(files.checklist, true), new Set(shape.items.map(item => item.id)))
      return { id, home: files.home, type: shape.type, title: document.title, items: shape.items, checks: parsed.checks, checklistSnapshot: parsed.snapshot, documentSnapshot: treeBytes.toString('base64'), selected: 0, dirty: false, error: '' }
    } catch (error) {
      return { id, type: '', nodes: [], marks: {}, items: [], checks: {}, points: [], selected: 0, collapsed: [], dirty: false, error: String(error) }
    }
  }

  function unansweredDiagrams() {
    const home = path.resolve(globalThis.process.env.HERMES_HOME || `${globalThis.process.env.HOME}/.hermes`)
    const dir = path.join(home, 'plugin-data', 'foundation', 'diagrams')
    try { storage('probe') } catch (error) {
      if (error.code === 'ENOENT') return []
      throw error
    }
    const rows = []
    for (const name of fs.readdirSync(dir)) {
      if (!name.endsWith('.json') || /\.(?:review|checklist|result)\.json$/.test(name)) continue
      const id = name.slice(0, -5)
      if (!/^[A-Za-z0-9_-]{1,80}$/.test(id)) continue
      const loaded = loadDiagram(id, true)
      if (loaded.error || !['tree', 'checklist', 'form'].includes(loaded.type)) continue
      if (loaded.type === 'form') {
        if (Object.keys(loaded.answers).length === 0) rows.push({ id, title: loaded.title, type: loaded.type })
        continue
      }
      const answerPath = loaded.type === 'tree' ? path.join(dir, `${id}.review.json`) : path.join(dir, `${id}.checklist.json`)
      let bytes
      try { bytes = regularFile(answerPath, true) } catch { continue }
      if (bytes === null) { rows.push({ id, title: loaded.title, type: loaded.type }); continue }
      let result
      try { result = JSON.parse(bytes.toString('utf8')) } catch { continue }
      const answers = loaded.type === 'tree' ? result?.marks : result?.checks
      const items = loaded.type === 'tree' ? loaded.nodes : loaded.items
      const answerField = loaded.type === 'tree' ? 'marks' : 'checks'
      if (!result || typeof result !== 'object' || Array.isArray(result) || result.version !== 1 || !answers || typeof answers !== 'object' || Array.isArray(answers)) continue
      const exactResult = Object.keys(result).length === 2 && Object.keys(result).every(key => ['version', answerField].includes(key))
      const answered = exactResult && items.length > 0 && items.every(item => Object.hasOwn(answers, item.id)) && Object.keys(answers).length === items.length && Object.values(answers).every(value => loaded.type === 'tree' ? ['agree', 'object', 'hold'].includes(value) : typeof value === 'boolean')
      if (!answered) rows.push({ id, title: loaded.title, type: loaded.type })
    }
    return rows.sort((a, b) => a.id.localeCompare(b.id))
  }

  function load(arg) {
    const ids = arg.trim().split(/\s+/).filter(Boolean)
    if (!ids.length) {
      try { return { mode: 'list', list: unansweredDiagrams(), filter: '', selected: 0, scroll: 0, error: '' } }
      catch (error) { return { mode: 'list', list: [], filter: '', selected: 0, scroll: 0, error: String(error) } }
    }
    if (ids.some(id => !/^[A-Za-z0-9_-]{1,80}$/.test(id))) return { mode: 'list', list: [], filter: '', selected: 0, scroll: 0, error: 'ID は英数字・_・- の1〜80文字で指定してください' }
    const unique = [...new Set(ids)]
    if (unique.length === 1) return loadDiagram(unique[0])
    const tabs = unique.map(id => loadDiagram(id))
    return { ...tabs[0], mode: 'view', tabs, activeTab: 0, scroll: 0, filter: '', filtering: false }
  }

  function activeDiagram(state) {
    return state.tabs?.[state.activeTab] || state
  }

  function renderLines(lines, state, t, ctx = {}) {
    const header = []
    if (state.tabs?.length > 1) header.push(h(Text, { key: 'tabs', color: t.color.muted }, state.tabs.map((tab, index) => `${index === state.activeTab ? '‹' : ''}${tab.id}${index === state.activeTab ? '›' : ''}`).join('  ')))
    const availableHeight = Math.max(2, (ctx.rows || 40) - header.length - 4)
    const needsScroll = lines.length > availableHeight
    const height = Math.max(1, availableHeight - (needsScroll ? 1 : 0))
    let start = Math.min(state.scroll || 0, Math.max(0, lines.length - height))
    if (Number.isInteger(ctx.focusIndex)) {
      if (ctx.focusIndex < start) start = ctx.focusIndex
      else if (ctx.focusIndex >= start + height) start = ctx.focusIndex - height + 1
      start = Math.max(0, Math.min(start, lines.length - height))
    }
    const shown = lines.slice(start, start + height)
    if (needsScroll) header.push(h(Text, { key: 'scroll', color: t.color.muted }, `${start + 1}-${Math.min(lines.length, start + height)} / ${lines.length}`))
    return h(sdk.Overlay, null, h(Dialog, { width: 88 }, ...header, ...shown))
  }

  function visibleNodes(state) {
    const children = new Map()
    for (const node of state.nodes) {
      const key = node.parent ?? ''
      if (!children.has(key)) children.set(key, [])
      children.get(key).push(node)
    }
    const collapsed = new Set(state.collapsed)
    const rows = []
    const visit = (parent, depth) => {
      for (const node of children.get(parent) || []) {
        rows.push({ ...node, depth, hasChildren: (children.get(node.id) || []).length > 0 })
        if (!collapsed.has(node.id)) visit(node.id, depth + 1)
      }
    }
    visit('', 0)
    return rows
  }

  function commitFormDraft(state) {
    const item = state.items[state.selected]
    if (item?.kind !== 'free-text' || !state.draft) return state
    if (!state.draft.trim() || Buffer.byteLength(state.draft, 'utf8') > 4096 || hasControlCharacters(state.draft)) return { ...state, error: '入力が空か、長さまたは文字が不正です' }
    return { ...state, answers: { ...state.answers, [item.id]: { kind: item.kind, value: state.draft } }, draft: '', dirty: true, error: '' }
  }

  function saveFormAndExit(state) {
    const next = commitFormDraft(state)
    if (next.error) return next
    if (!next.dirty) return null
    const saved = save(next)
    return saved.dirty || saved.error ? saved : null
  }

  function save(state) {
    let temp
    let lockPath
    let lockAcquired = false
    try {
      const files = storage(state.id)
      lockPath = path.join(path.dirname(files.tree), `.${state.id}.write.lock`)
      const lockFd = fs.openSync(lockPath, 'wx', 0o600)
      fs.closeSync(lockFd)
      lockAcquired = true
      if (state.type === 'form') {
        assertDocumentUnchanged(files.tree, state.treeSnapshot, 'form')
        const current = regularFile(files.result, true)
        const snapshot = current === null ? null : current.toString('base64')
        if (snapshot !== state.resultSnapshot) throw new Error('form results changed externally; reload before saving')
        parseFormResult(current, state.items)
        temp = `${files.result}.${globalThis.process.pid}.${Date.now()}.tmp`
        fs.writeFileSync(temp, JSON.stringify({ version: 1, answers: state.answers }), { flag: 'wx', mode: 0o600 })
        const beforeRename = regularFile(files.result, true)
        if ((beforeRename === null ? null : beforeRename.toString('base64')) !== state.resultSnapshot) throw new Error('form results changed externally; reload before saving')
        assertDocumentUnchanged(files.tree, state.treeSnapshot, 'form')
        fs.renameSync(temp, files.result)
        return { ...state, resultSnapshot: fs.readFileSync(files.result).toString('base64'), dirty: false, error: '' }
      }
      if (state.type === 'checklist') {
        assertDocumentUnchanged(files.tree, state.documentSnapshot, 'checklist')
        const current = regularFile(files.checklist, true)
        const snapshot = current === null ? null : current.toString('base64')
        if (snapshot !== state.checklistSnapshot) throw new Error('checklist state changed externally; reload before saving')
        if (current !== null) parseChecklist(current, new Set(state.items.map(item => item.id)))
        temp = `${files.checklist}.${globalThis.process.pid}.${Date.now()}.tmp`
        fs.writeFileSync(temp, JSON.stringify({ version: 1, checks: state.checks }), { flag: 'wx', mode: 0o600 })
        const beforeRename = regularFile(files.checklist, true)
        if ((beforeRename === null ? null : beforeRename.toString('base64')) !== state.checklistSnapshot) throw new Error('checklist state changed externally; reload before saving')
        assertDocumentUnchanged(files.tree, state.documentSnapshot, 'checklist')
        fs.renameSync(temp, files.checklist)
        return { ...state, checklistSnapshot: fs.readFileSync(files.checklist).toString('base64'), dirty: false, error: '' }
      }
      if (state.type !== 'tree') throw new Error('this diagram type has no editable state')
      assertTreeUnchanged(files.tree, state.treeSnapshot)
      const current = regularFile(files.review, true)
      const currentSnapshot = current === null ? null : current.toString('base64')
      if (currentSnapshot !== state.reviewSnapshot) throw new Error('review result changed externally; reload before saving')
      if (current !== null) parseReview(current, new Set(state.nodes.map(node => node.id)))
      temp = `${files.review}.${globalThis.process.pid}.${Date.now()}.tmp`
      fs.writeFileSync(temp, JSON.stringify({ version: 1, marks: state.marks }), { flag: 'wx', mode: 0o600 })
      const beforeRename = regularFile(files.review, true)
      const beforeRenameSnapshot = beforeRename === null ? null : beforeRename.toString('base64')
      if (beforeRenameSnapshot !== state.reviewSnapshot) throw new Error('review result changed externally; reload before saving')
      assertTreeUnchanged(files.tree, state.treeSnapshot)
      fs.renameSync(temp, files.review)
      return { ...state, reviewSnapshot: fs.readFileSync(files.review).toString('base64'), dirty: false, error: '' }
    } catch (error) {
      if (temp) {
        try { fs.unlinkSync(temp) } catch {}
      }
      return { ...state, error: error.code === 'EEXIST' ? '保存できない: diagram write lock is held' : `保存できない: ${String(error)}` }
    } finally {
      if (lockAcquired) {
        try { fs.unlinkSync(lockPath) } catch {}
      }
    }
  }

  const app = {
    id: 'foundation-diagram',
    help: '未回答の図を一覧し、複数の図をタブで確認する (arg: [ID ...])',
    mode: 'modal',
    usage: 'usage: /foundation-diagram [ID ...]',
    init: load,
    reduce(state, { ch, key }) {
      if (state.type === 'form' && (key?.escape || (ch === 'q' && state.items[state.selected]?.kind !== 'free-text'))) return saveFormAndExit(state)
      if (key?.escape && state.filtering) return { ...state, filtering: false }
      if (key?.escape || (ch === 'q' && state.type !== 'form' && !(state.mode === 'list' && state.filtering))) return null
      if (state.mode === 'list') {
        const matches = state.list.filter(item => `${item.id} ${item.title} ${item.type}`.toLocaleLowerCase().includes(state.filter.toLocaleLowerCase()))
        if (state.filtering) {
          if (key?.return) return { ...state, filtering: false }
          if (key?.backspace) return { ...state, filter: state.filter.slice(0, -1), selected: 0, scroll: 0 }
          if (ch && !/[\u0000-\u001f\u007f-\u009f]/u.test(ch)) return { ...state, filter: (state.filter + ch).slice(0, 128), selected: 0, scroll: 0 }
          return state
        }
        if (ch === '/') return { ...state, filtering: true }
        if (key?.upArrow || key?.wheelUp) return { ...state, selected: Math.max(0, state.selected - 1) }
        if (key?.downArrow || key?.wheelDown) return { ...state, selected: Math.min(Math.max(0, matches.length - 1), state.selected + 1) }
        if (key?.pageUp) return { ...state, selected: Math.max(0, state.selected - 8), scroll: Math.max(0, state.scroll - 8) }
        if (key?.pageDown) return { ...state, selected: Math.min(Math.max(0, matches.length - 1), state.selected + 8), scroll: state.scroll + 8 }
        if (key?.return && matches[state.selected]) {
          const opened = loadDiagram(matches[state.selected].id)
          return { ...opened, mode: 'view', tabs: [opened], activeTab: 0, scroll: 0, filter: '', filtering: false }
        }
        return state
      }
      if (state.tabs?.length) {
        if (key?.tab) {
          const index = (state.activeTab + (key?.shift ? state.tabs.length - 1 : 1)) % state.tabs.length
          return { ...state.tabs[index], mode: 'view', tabs: state.tabs, activeTab: index, scroll: 0, filter: '', filtering: false }
        }
        if (key?.pageUp || key?.wheelUp) return { ...state, scroll: Math.max(0, state.scroll - (key?.pageUp ? 8 : 3)) }
        if (key?.pageDown || key?.wheelDown) return { ...state, scroll: state.scroll + (key?.pageDown ? 8 : 3) }
        const current = activeDiagram(state)
        const updated = app.reduce(current, { ch, key })
        if (!updated || updated === current) return updated
        const tabs = state.tabs.map((tab, index) => index === state.activeTab ? updated : tab)
        return { ...updated, mode: 'view', tabs, activeTab: state.activeTab, scroll: state.scroll, filter: state.filter, filtering: state.filtering }
      }
      if (key?.pageUp || key?.wheelUp) return { ...state, scroll: Math.max(0, (state.scroll || 0) - (key?.pageUp ? 8 : 3)) }
      if (key?.pageDown || key?.wheelDown) return { ...state, scroll: (state.scroll || 0) + (key?.pageDown ? 8 : 3) }
      if (!state.type) return state
      if (state.type === 'form') {
        const item = state.items[state.selected]
        if (item?.kind === 'free-text' && state.draft && (key?.upArrow || key?.downArrow || key?.wheelDown)) return { ...state, error: '自由記述を Enter で確定してください' }
        if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1), draft: '', error: '' }
        if (key?.downArrow || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(state.items.length - 1, state.selected + 1), draft: '', error: '' }
        if (!item) return state
        if (key?.ctrl && ch === 's') {
          const next = commitFormDraft(state)
          return state.draft && next.error ? next : save(next)
        }
        const saveAnswer = answer => ({ ...state, answers: { ...state.answers, [item.id]: answer }, draft: '', dirty: true, error: '' })
        if (item.kind === 'yes-no' && (ch === 'y' || ch === 'n')) return saveAnswer({ kind: item.kind, value: ch === 'y' })
        if (item.kind === 'single-choice' && /^[1-9]$/.test(ch)) {
          const option = item.options[Number(ch) - 1]
          if (option) return saveAnswer({ kind: item.kind, value: option.id })
        }
        if (item.kind === 'multiple-choice' && /^[1-9]$/.test(ch)) {
          const option = item.options[Number(ch) - 1]
          if (!option) return state
          const old = state.answers[item.id]?.kind === item.kind ? state.answers[item.id].value : []
          const answers = { ...state.answers }
          if (old.includes(option.id)) {
            const remaining = old.filter(id => id !== option.id)
            if (remaining.length) answers[item.id] = { kind: item.kind, value: remaining }
            else delete answers[item.id]
            return { ...state, answers, draft: '', dirty: true, error: '' }
          }
          return saveAnswer({ kind: item.kind, value: [...old, option.id] })
        }
        if (item.kind === 'free-text') {
          if (key?.backspace) return { ...state, draft: [...state.draft].slice(0, -1).join(''), error: '' }
          if (key?.return) {
            if (!state.draft.trim() || Buffer.byteLength(state.draft, 'utf8') > 4096 || hasControlCharacters(state.draft)) return { ...state, error: '入力が空か、長さまたは文字が不正です' }
            return saveAnswer({ kind: item.kind, value: state.draft })
          }
          if (typeof ch === 'string' && ch && !hasControlCharacters(ch)) {
            const draft = state.draft + ch
            if (Buffer.byteLength(draft, 'utf8') <= 4096) return { ...state, draft, error: '' }
          }
        }
        return state
      }
      if (state.type === 'checklist') {
        const selected = state.items[state.selected]
        if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1), error: '' }
        if (key?.downArrow || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(state.items.length - 1, state.selected + 1), error: '' }
        if (selected && (ch === ' ' || key?.return)) return { ...state, checks: { ...state.checks, [selected.id]: !state.checks[selected.id] }, dirty: true, error: '' }
        if (ch === 's') return save(state)
        return state
      }
      if (state.type === 'quadrant') return state
      if (state.type === 'table') {
        if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1) }
        if (key?.downArrow) return { ...state, selected: Math.min(Math.max(0, state.rows.length - 1), state.selected + 1) }
        return state
      }
      if (state.type === 'sequence' || state.type === 'timeline') {
        const count = state.events.length
        if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1) }
        if (key?.downArrow || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(Math.max(0, count - 1), state.selected + 1) }
        return state
      }
      const rows = visibleNodes(state)
      const selected = rows[state.selected]
      if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1), error: '' }
      if (key?.downArrow || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(rows.length - 1, state.selected + 1), error: '' }
      if (key?.leftArrow && selected) {
        if (selected.hasChildren && !state.collapsed.includes(selected.id)) return { ...state, collapsed: [...state.collapsed, selected.id] }
        const parentIndex = rows.findIndex(row => row.id === selected.parent)
        return parentIndex >= 0 ? { ...state, selected: parentIndex } : state
      }
      if (key?.return && selected?.hasChildren) {
        const collapsed = state.collapsed.includes(selected.id)
          ? state.collapsed.filter(id => id !== selected.id)
          : [...state.collapsed, selected.id]
        return { ...state, collapsed }
      }
      if (key?.rightArrow && selected?.hasChildren) return { ...state, collapsed: state.collapsed.filter(id => id !== selected.id) }
      if (key?.return && selected && !selected.hasChildren) {
        const parentIndex = rows.findIndex(row => row.id === selected.parent)
        return parentIndex >= 0 ? { ...state, selected: parentIndex } : state
      }
      if (ch === 's' && state.type !== 'flow') return save(state)
      if (state.type !== 'flow' && selected && ['a', 'o', 'h'].includes(ch)) {
        const value = { a: 'agree', o: 'object', h: 'hold' }[ch]
        const marks = { ...state.marks }
        if (marks[selected.id] === value) delete marks[selected.id]
        else marks[selected.id] = value
        return { ...state, marks, dirty: true, error: '' }
      }
      return state
    },
    render({ state, t, rows: terminalRows }) {
      if (state.mode === 'list') {
        const matches = state.list.filter(item => `${item.id} ${item.title} ${item.type}`.toLocaleLowerCase().includes(state.filter.toLocaleLowerCase()))
        const lines = [h(Text, { key: 'list-title', bold: true, color: t.color.label }, '未回答の図')]
        lines.push(h(Text, { key: 'filter', color: t.color.muted }, `${state.filtering ? '検索入力: ' : '絞り込み: '}${state.filter || '（なし）'}`))
        if (state.error) lines.push(h(Text, { key: 'list-error', color: t.color.error }, clipDisplay(`読み込めない: ${state.error}`, 86)))
        else if (!matches.length) lines.push(h(Text, { key: 'empty', color: t.color.muted }, state.filter ? '一致する図はありません' : '未回答の図はありません'))
        for (const [index, item] of matches.entries()) lines.push(h(Text, { key: item.id, color: index === state.selected ? t.color.primary : t.color.text }, `${index === state.selected ? '›' : ' '} ${item.id}  ${clipDisplay(item.title, 48)}  (${item.type})`))
        lines.push(h(Text, { key: 'list-help', color: t.color.muted }, '/ 絞り込み  ↑↓ 選択  Enter 開く  q/Esc 閉じる'))
        return renderLines(lines, state, t, { rows: terminalRows, focusIndex: 2 + (state.error || !matches.length ? 1 : 0) + state.selected })
      }
      if (state.type === 'form') {
        const lines = [h(Text, { key: 'title', bold: true, color: t.color.label }, clipDisplay(`フォーム: ${state.title || state.id}`, 86))]
        for (const [index, item] of state.items.entries()) {
          const answer = state.answers[item.id]
          const value = answer?.kind === item.kind ? (item.kind === 'multiple-choice' ? answer.value.join(', ') : String(answer.value)) : '未回答'
          lines.push(h(Text, { key: item.id, color: index === state.selected ? t.color.primary : t.color.text }, `${index === state.selected ? '›' : ' '} ${item.label} [${value}]`))
          if (index === state.selected && ['single-choice', 'multiple-choice'].includes(item.kind)) item.options.forEach((option, optionIndex) => lines.push(h(Text, { key: `${item.id}-${option.id}`, color: t.color.muted }, `${optionIndex + 1}. ${option.label} (${option.id})`)))
          if (index === state.selected && item.kind === 'yes-no') lines.push(h(Text, { key: 'yes-no', color: t.color.muted }, 'y: はい / n: いいえ'))
          if (index === state.selected && item.kind === 'free-text') {
            lines.push(h(Text, { key: 'draft', color: t.color.muted }, `入力: ${state.draft || '（未入力）'}`))
            lines.push(h(Text, { key: 'ime-fallback', color: t.color.muted }, '日本語IMEが使えない場合: ローマ字入力、または会話で回答後にCLIで保存'))
          }
        }
        if (state.error) lines.push(h(Text, { key: 'error', color: t.color.error }, clipDisplay(state.error, 86)))
        lines.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 項目移動  選択肢 1-9  複数選択は切替  自由記述 Enter確定  Ctrl+S 保存  Esc 保存して閉じる (自由記述中 q は文字)'))
        return renderLines(lines, state, t, { rows: terminalRows, focusIndex: 1 + state.selected })
      }
      if (state.type === 'numeric') {
        const cells = 20
        const ratio = value => {
          const span = state.max * 0.5 - state.min * 0.5
          const scaled = span === 0 ? (value - state.min) / (state.max - state.min) : (value * 0.5 - state.min * 0.5) / span
          return Math.max(0, Math.min(1, scaled))
        }
        const valueText = value => `${Object.is(value, -0) ? '0' : value}${state.unit}`
        const lines = [h(Text, { key: 'title', bold: true, color: t.color.label }, clipDisplay(`${state.title} (${state.kind})`, 86)), h(Text, { key: 'range', color: t.color.muted }, clipDisplay(`範囲 ${state.min}${state.unit} ～ ${state.max}${state.unit}`, 86))]
        if (state.kind === 'gauge') {
          const point = state.points[0]
          if (point) lines.push(h(Text, { key: point.id, color: t.color.primary }, clipDisplay(`${point.label} ${gauge(ratio(point.value), cells)} ${valueText(point.value)}`, 86)))
        } else if (state.kind === 'bar') {
          const baseline = ratio(Math.max(state.min, Math.min(state.max, 0)))
          const leftWidth = Math.round(baseline * cells)
          const rightWidth = cells - leftWidth
          const leftBars = hbars([...state.points.map(point => Math.max(0, baseline - ratio(point.value))), baseline], leftWidth).slice(0, state.points.length)
          const rightBars = hbars([...state.points.map(point => Math.max(0, ratio(point.value) - baseline)), 1 - baseline], rightWidth).slice(0, state.points.length)
          for (let index = 0; index < state.points.length; index++) {
            const left = [...leftBars[index]].reverse().join('')
            const bar = `${left}${rightBars[index]}`
            const point = state.points[index]
            lines.push(h(Text, { key: point.id, color: t.color.text }, clipDisplay(`${point.label} ${bar} ${valueText(point.value)}`, 86)))
          }
        } else {
          const trend = sparkline([0, 100, ...state.points.map(point => Math.round(ratio(point.value) * 7) * 12.5 + 0.1)], state.points.length + 2).slice(2)
          lines.push(h(Text, { key: 'trend', color: t.color.primary }, clipDisplay(`${trend} ${state.unit}`, 86)))
          for (const point of state.points) lines.push(h(Text, { key: point.id, color: t.color.text }, clipDisplay(`${point.label}: ${valueText(point.value)}`, 86)))
        }
        lines.push(h(Text, { key: 'help', color: t.color.muted }, '表示専用  q/Esc 閉じる'))
        return renderLines(lines, state, t, { rows: terminalRows })
      }
      if (state.type === 'checklist' || state.type === 'quadrant') {
        const lines = [h(Text, { key: 'title', bold: true, color: t.color.label }, clipDisplay(`${state.type === 'checklist' ? 'チェックリスト' : '四象限'}: ${state.title || state.id || '(IDなし)'}`, 86))]
        if (state.error && !state.items.length && !state.points.length) lines.push(h(Text, { key: 'load-error', color: t.color.error }, clipDisplay(`読み込めない: ${state.error}`, 86)))
        else if (state.type === 'checklist') {
          for (const [index, item] of state.items.entries()) {
            const checked = Object.hasOwn(state.checks, item.id) ? state.checks[item.id] : null
            const marker = checked === true ? '✓' : checked === false ? '✗' : '?'
            const prefix = `${index === state.selected ? '›' : ' '} [${marker}] `
            const suffix = `  (${item.id})`
            lines.push(h(Text, { key: item.id, color: index === state.selected ? t.color.primary : t.color.text }, `${prefix}${clipDisplay(item.label, Math.max(1, 86 - displayWidth(prefix) - displayWidth(suffix)))}${suffix}`))
          }
          if (state.error) lines.push(h(Text, { key: 'error', color: t.color.error }, clipDisplay(state.error, 86)))
          lines.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 移動  Space/Enter チェック切替  s 保存  q/Esc 閉じる'))
        } else {
          for (const [index, line] of state.plotLines.entries()) {
            lines.push(h(Text, { key: `plot-${index}`, color: t.color.text }, clipDisplay(line, 86)))
          }
          lines.push(h(Text, { key: 'help', color: t.color.muted }, 'CLIの描画結果を表示  q/Esc 閉じる'))
        }
        return renderLines(lines, state, t, { rows: terminalRows })
      }
      const eventDiagram = state.type === 'sequence' || state.type === 'timeline'
      const rows = eventDiagram || state.type === 'table' ? [] : visibleNodes(state)
      const tableDiagram = state.type === 'table'
      const title = state.type === 'flow' ? `フロー図: ${state.id || '(IDなし)'}` : eventDiagram ? `${state.type === 'sequence' ? 'シーケンス図' : 'タイムライン'}: ${state.title}` : tableDiagram ? `表: ${state.title}` : `ロジックツリー: ${state.id || '(IDなし)'}`
      const content = state.type === 'flow' || eventDiagram || tableDiagram ? wrapText(title, '', 80).map((line, index) => h(Text, { key: `title-${index}`, bold: true, color: t.color.label }, line)) : [h(Text, { key: 'title', bold: true, color: t.color.label }, title)]
      if (state.error && !eventDiagram && !state.nodes?.length) content.push(h(Text, { key: 'load-error', color: t.color.error }, `読み込めない: ${state.error}`))
      else if (eventDiagram) {
        if (state.type === 'sequence') for (const [lineIndex, line] of wrapText(`参加者: ${state.participants.join(' | ')}`, '', 80).entries()) content.push(h(Text, { key: `participants-${lineIndex}`, color: t.color.muted }, line))
        for (const [index, event] of state.events.entries()) {
          const line = state.type === 'sequence' ? `${event.from} → ${event.to}: ${event.message}` : `${event.date} | ${event.label}`
          for (const [lineIndex, wrapped] of wrapText(`${index === state.selected ? '›' : ' '} ${line}`, '  ', 80).entries()) content.push(h(Text, { key: `${event.id}-${lineIndex}`, color: index === state.selected ? t.color.primary : t.color.text }, wrapped))
        }
        if (state.error) content.push(h(Text, { key: 'error', color: t.color.error }, state.error))
        content.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 移動  q/Esc 閉じる'))
      } else if (tableDiagram) {
        for (const [rowIndex, row] of state.rows.entries()) {
          for (const [lineIndex, line] of wrapText(`${rowIndex === state.selected ? '›' : ' '} ${row.label} (${row.id})`, '  ', 80).entries()) content.push(h(Text, { key: `${row.id}-label-${lineIndex}`, color: rowIndex === state.selected ? t.color.primary : t.color.text }, line))
          for (const [columnIndex, column] of state.columns.entries()) {
            for (const [lineIndex, line] of wrapText(`${column.label}: ${row.cells[columnIndex]}`, '    ', 80).entries()) content.push(h(Text, { key: `${row.id}-${column.id}-${lineIndex}`, color: t.color.text }, line))
          }
        }
        if (state.error) content.push(h(Text, { key: 'error', color: t.color.error }, state.error))
        content.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 移動  表示専用  q/Esc 閉じる'))
      } else {
        for (const [index, row] of rows.entries()) {
          if (state.type === 'flow') {
            for (const [lineIndex, line] of wrapText(`${index === state.selected ? '›' : ' '} ${row.label}  (${row.id})`, '').entries()) content.push(h(Text, { key: `${row.id}-${lineIndex}`, color: index === state.selected ? t.color.primary : t.color.text }, line))
            for (const edge of state.edges.filter(edge => edge.from === row.id)) {
              const target = state.nodes.find(node => node.id === edge.to)
              for (const [lineIndex, line] of wrapText(`    └─ ${edge.label ? `${edge.label} → ` : '→ '}${target.label}  (${target.id})`, '').entries()) content.push(h(Text, { key: `${edge.from}-${edge.to}-${lineIndex}`, color: t.color.muted }, line))
            }
            continue
          }
          const mark = state.marks[row.id]
          const marker = mark === 'agree' ? '✓' : mark === 'object' ? '×' : mark === 'hold' ? '…' : ' '
          const branch = row.hasChildren ? (state.collapsed.includes(row.id) ? '▸' : '▾') : ' '
          const line = `${index === state.selected ? '›' : ' '} ${'  '.repeat(row.depth)}${branch} [${marker}] ${row.label}  (${row.id})`
          content.push(h(Text, { key: row.id, color: index === state.selected ? t.color.primary : t.color.text }, line))
        }
        if (state.error) content.push(h(Text, { key: 'error', color: t.color.error }, state.error))
        content.push(h(Text, { key: 'help', color: t.color.muted }, state.type === 'flow' ? '↑↓ 移動  q/Esc 閉じる' : '↑↓ 移動  ←→/Enter 開閉  a agree  o object  h hold  s 保存  q/Esc 閉じる'))
      }
      return renderLines(content, state, t, { rows: terminalRows })
    }
  }
  defineWidgetApp(app)
}
