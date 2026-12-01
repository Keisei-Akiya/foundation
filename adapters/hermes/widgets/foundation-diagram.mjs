// Managed by foundation. Do not edit this copy.
// File reads inside widgets and Esc delivery during IME composition remain unverified on the real TUI.
// The widget keeps edits in memory until an explicit save.
export default function register(sdk) {
  const { Text, Dialog, defineWidgetApp, h } = sdk
  const fs = globalThis.process?.getBuiltinModule?.('node:fs')
  const path = globalThis.process?.getBuiltinModule?.('node:path')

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
    return { home, dir, tree: path.join(dir, `${id}.json`), review: path.join(dir, `${id}.review.json`) }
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
      if (point === 0 || point < 32 || (point >= 0x7f && point < 0xa0) || /\p{Mark}/u.test(character)) return width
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

  function validText(value) {
    return typeof value === 'string' && value.trim().length > 0 && Buffer.byteLength(value, 'utf8') <= 4096 && !/[\u0000-\u001f\u007f-\u009f✔⚠]/u.test(value)
  }

  function validEventDocument(document) {
    const sequence = document?.type === 'sequence'
    const timeline = document?.type === 'timeline'
    const documentKeys = ['version', 'type', 'title', 'body']
    const bodyKeys = sequence ? ['participants', 'events'] : ['events']
    if (document?.version !== 1 || (!sequence && !timeline) || Object.keys(document).some(key => !documentKeys.includes(key)) || !validText(document.title) || !document.body || Object.keys(document.body).some(key => !bodyKeys.includes(key))) throw new Error('invalid sequence or timeline document')
    const events = document.body.events
    if (!Array.isArray(events) || events.length > 1000) throw new Error('invalid diagram events')
    const ids = new Set()
    if (sequence) {
      const participants = document.body.participants
      if (!Array.isArray(participants) || participants.length === 0 || participants.length > 1000 || participants.some(name => !validText(name)) || new Set(participants).size !== participants.length) throw new Error('invalid sequence participants')
      for (const event of events) {
        if (!event || !validText(event.id) || !validText(event.from) || !validText(event.to) || !participants.includes(event.from) || !participants.includes(event.to) || event.from === event.to || !validText(event.message) || ids.has(event.id)) throw new Error('invalid sequence event')
        ids.add(event.id)
      }
    } else {
      let previousDate = ''
      for (const event of events) {
        if (!event || !validText(event.id) || !validText(event.date) || !validText(event.label) || ids.has(event.id) || (previousDate && previousDate > event.date)) throw new Error('invalid timeline event order or content')
        ids.add(event.id)
        previousDate = event.date
      }
    }
    return document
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

  function load(arg) {
    const id = arg.trim()
    if (!/^[A-Za-z0-9_-]{1,80}$/.test(id)) {
      return { id, error: 'usage: /foundation-diagram <ID>', nodes: [], marks: {}, selected: 0, collapsed: [], dirty: false }
    }
    try {
      const files = storage(id)
      const treeBytes = regularFile(files.tree)
      const tree = JSON.parse(treeBytes.toString('utf8'))
      if (tree?.type === 'sequence' || tree?.type === 'timeline') {
        const document = validEventDocument(tree)
        return { id, type: document.type, title: document.title, participants: document.body.participants || [], events: document.type === 'timeline' ? [...document.body.events].sort((a, b) => a.date.localeCompare(b.date) || a.id.localeCompare(b.id)) : document.body.events, selected: 0, error: '' }
      }
      const diagram = tree.type === 'flow' ? validFlow(tree) : { nodes: validTree(tree), edges: [] }
      const { nodes, edges } = diagram
      if (tree.type === 'flow') return { id, home: files.home, type: 'flow', nodes, edges, treeSnapshot: treeBytes.toString('base64'), marks: {}, selected: 0, collapsed: [], dirty: false, error: '' }
      const parsedReview = parseReview(regularFile(files.review, true), new Set(nodes.map(node => node.id)))
      return { id, home: files.home, type: 'tree', nodes, edges, treeSnapshot: treeBytes.toString('base64'), marks: parsedReview.marks, reviewSnapshot: parsedReview.snapshot, selected: 0, collapsed: [], dirty: false, error: '' }
    } catch (error) {
      return { id, nodes: [], marks: {}, selected: 0, collapsed: [], dirty: false, error: String(error) }
    }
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

  function save(state) {
    let temp
    try {
      const files = storage(state.id)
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
      return { ...state, error: `保存できない: ${String(error)}` }
    }
  }

  defineWidgetApp({
    id: 'foundation-diagram',
    help: 'ロジックツリーを確認して印を付ける (arg: ID)',
    mode: 'modal',
    usage: 'usage: /foundation-diagram <ID>',
    init: load,
    reduce(state, { ch, key }) {
      if (key?.escape || ch === 'q') return null
      if (state.error && state.type !== 'tree' && state.type !== 'flow' && state.type !== 'sequence' && state.type !== 'timeline') return state
      if (state.type === 'sequence' || state.type === 'timeline') {
        const count = state.events.length
        if (key?.upArrow) return { ...state, selected: Math.max(0, state.selected - 1) }
        if (key?.downArrow || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(Math.max(0, count - 1), state.selected + 1) }
        return state
      }
      if (state.error && !state.nodes.length) return state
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
    render({ state, t }) {
      const eventDiagram = state.type === 'sequence' || state.type === 'timeline'
      const rows = eventDiagram ? [] : visibleNodes(state)
      const title = state.type === 'flow' ? `フロー図: ${state.id || '(IDなし)'}` : eventDiagram ? `${state.type === 'sequence' ? 'シーケンス図' : 'タイムライン'}: ${state.title}` : `ロジックツリー: ${state.id || '(IDなし)'}`
      const content = state.type === 'flow' ? wrapText(title, '').map((line, index) => h(Text, { key: `title-${index}`, bold: true, color: t.color.label }, line)) : [h(Text, { key: 'title', bold: true, color: t.color.label }, title)]
      if (state.error && !eventDiagram && !state.nodes?.length) content.push(h(Text, { key: 'load-error', color: t.color.error }, `読み込めない: ${state.error}`))
      else if (eventDiagram) {
        if (state.type === 'sequence') content.push(h(Text, { key: 'participants', color: t.color.muted }, `参加者: ${state.participants.join(' | ')}`))
        for (const [index, event] of state.events.entries()) {
          const line = state.type === 'sequence' ? `${event.from} → ${event.to}: ${event.message}` : `${event.date} | ${event.label}`
          content.push(h(Text, { key: event.id, color: index === state.selected ? t.color.primary : t.color.text }, `${index === state.selected ? '›' : ' '} ${line}`))
        }
        if (state.error) content.push(h(Text, { key: 'error', color: t.color.error }, state.error))
        content.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 移動  q/Esc 閉じる'))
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
      return h(sdk.Overlay, null, h(Dialog, { width: 88 }, ...content))
    }
  })
}
