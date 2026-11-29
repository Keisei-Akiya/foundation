// File reads inside widgets and Esc delivery during IME composition remain unverified on the real TUI.
// The widget keeps edits in memory until an explicit save.
export default function register(sdk) {
  const { Text, Dialog, defineWidgetApp, h } = sdk

  function load(arg) {
    const id = arg.trim()
    if (!/^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/.test(id)) {
      return { id, error: 'usage: /tree-review <ID>', nodes: [], marks: {}, selected: 0, collapsed: [], dirty: false }
    }
    try {
      const fs = globalThis.process?.getBuiltinModule?.('node:fs')
      if (!fs) throw new Error('node:fs is unavailable')
      const home = globalThis.process.env.HERMES_HOME || `${globalThis.process.env.HOME}/.hermes`
      const path = `${home}/plugin-data/foundation/diagrams/${id}.json`
      const tree = JSON.parse(fs.readFileSync(path, 'utf8'))
      if (tree.version !== 1 || tree.type !== 'tree' || !tree.body || !Array.isArray(tree.body.nodes)) throw new Error('invalid logic tree document')
      const nodes = tree.body.nodes
      const ids = new Set(nodes.map(node => node.id))
      if (nodes.some(node => typeof node.id !== 'string' || typeof node.label !== 'string' || (node.parent !== null && !ids.has(node.parent)))) throw new Error('invalid logic tree nodes')
      let marks = {}
      try {
        const review = JSON.parse(fs.readFileSync(`${home}/plugin-data/foundation/diagrams/${id}.review.json`, 'utf8'))
        if (review.version === 1 && review.marks && typeof review.marks === 'object' && !Array.isArray(review.marks)) {
          marks = Object.fromEntries(Object.entries(review.marks).filter(([nodeId, mark]) => ids.has(nodeId) && ['agree', 'object', 'hold'].includes(mark)))
        }
      } catch {}
      return { id, home, nodes, marks, selected: 0, collapsed: [], dirty: false, error: '' }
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
    try {
      const fs = globalThis.process?.getBuiltinModule?.('node:fs')
      if (!fs) throw new Error('node:fs is unavailable')
      const dir = `${state.home}/plugin-data/foundation/diagrams`
      const target = `${dir}/${state.id}.review.json`
      const temp = `${target}.${globalThis.process.pid}.${Date.now()}.tmp`
      fs.writeFileSync(temp, JSON.stringify({ version: 1, marks: state.marks }), { flag: 'wx', mode: 0o600 })
      try { fs.renameSync(temp, target) } catch (error) {
        try { fs.unlinkSync(temp) } catch {}
        throw error
      }
      return null
    } catch (error) {
      return { ...state, error: `保存できない: ${String(error)}` }
    }
  }

  defineWidgetApp({
    id: 'tree-review',
    help: 'ロジックツリーを確認して印を付ける (arg: ID)',
    mode: 'modal',
    usage: 'usage: /tree-review <ID>',
    init: load,
    reduce(state, { ch, key }) {
      if (key?.escape || ch === 'q') return null
      if (state.error && !state.nodes.length) return state
      const rows = visibleNodes(state)
      const selected = rows[state.selected]
      if (key?.up) return { ...state, selected: Math.max(0, state.selected - 1), error: '' }
      if (key?.down || key?.wheelDown) return key?.wheelDown ? state : { ...state, selected: Math.min(rows.length - 1, state.selected + 1), error: '' }
      if (key?.left && selected) {
        if (selected.hasChildren && !state.collapsed.includes(selected.id)) return { ...state, collapsed: [...state.collapsed, selected.id] }
        const parentIndex = rows.findIndex(row => row.id === selected.parent)
        return parentIndex >= 0 ? { ...state, selected: parentIndex } : state
      }
      if ((key?.right || key?.enter) && selected?.hasChildren) return { ...state, collapsed: state.collapsed.filter(id => id !== selected.id) }
      if (key?.enter && selected && !selected.hasChildren) {
        const parentIndex = rows.findIndex(row => row.id === selected.parent)
        return parentIndex >= 0 ? { ...state, selected: parentIndex } : state
      }
      if (ch === 's') return save(state)
      if (selected && ['a', 'o', 'h'].includes(ch)) {
        const value = { a: 'agree', o: 'object', h: 'hold' }[ch]
        const marks = { ...state.marks }
        if (marks[selected.id] === value) delete marks[selected.id]
        else marks[selected.id] = value
        return { ...state, marks, dirty: true, error: '' }
      }
      return state
    },
    render({ state, t }) {
      const rows = visibleNodes(state)
      const content = [h(Text, { key: 'title', bold: true, color: t.color.label }, `ロジックツリー: ${state.id || '(IDなし)'}`)]
      if (state.error && !state.nodes.length) content.push(h(Text, { key: 'load-error', color: t.color.error }, `読み込めない: ${state.error}`))
      else {
        for (const [index, row] of rows.entries()) {
          const mark = state.marks[row.id]
          const marker = mark === 'agree' ? '✓' : mark === 'object' ? '×' : mark === 'hold' ? '…' : ' '
          const branch = row.hasChildren ? (state.collapsed.includes(row.id) ? '▸' : '▾') : ' '
          const line = `${index === state.selected ? '›' : ' '} ${'  '.repeat(row.depth)}${branch} [${marker}] ${row.label}  (${row.id})`
          content.push(h(Text, { key: row.id, color: index === state.selected ? t.color.primary : t.color.text }, line))
        }
        if (state.error) content.push(h(Text, { key: 'error', color: t.color.error }, state.error))
        content.push(h(Text, { key: 'help', color: t.color.muted }, '↑↓ 移動  ←→/Enter 開閉  a agree  o object  h hold  s 保存  q/Esc 閉じる'))
      }
      return h(sdk.Overlay, null, h(Dialog, { width: 88 }, ...content))
    }
  })
}
