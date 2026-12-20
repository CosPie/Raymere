import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { parse } from 'svelte/compiler'
import ts from 'typescript'

const read = (file) => readFileSync(file, 'utf8')
const pack = (name) => JSON.parse(read('src/i18n/' + name + '.json'))
const keys = new Set()
function key(value, file) {
  assert.equal(typeof value, 'string', file + ' needs a literal English translation key')
  keys.add(value)
}

// Collect t() calls in both Svelte markup and the standalone state module.
for (const file of readdirSync('src', { recursive: true })) {
  const path = 'src/' + file
  if (file.endsWith('.svelte')) {
    const visit = (node) => {
      if (!node || typeof node !== 'object') return
      if (node.type === 'CallExpression' && node.callee.name === 't') key(node.arguments[1].value, file)
      for (const field in node) if (field !== 'metadata') visit(node[field])
    }
    visit(parse(read(path), { modern: true }))
  } else if (file.endsWith('.svelte.ts')) {
    const visit = (node) => {
      if (ts.isCallExpression(node) && node.expression.text === 't') key(node.arguments[1].text, file)
      ts.forEachChild(node, visit)
    }
    visit(ts.createSourceFile(path, read(path), ts.ScriptTarget.ESNext))
  }
}
// Native menu tuples and tr() calls use adjacent Chinese and English literals.
for (const file of ['quick/layout', 'quick/interaction', 'shell', 'cli']) {
  const code = read('src-tauri/src/' + file + '.rs')
  for (const match of code.matchAll(/"[^"\n]*[\p{Script=Han}][^"\n]*",\s*"([^"\n]+)"/gu))
    key(match[1], file)
}
const languages = Object.keys(pack('languages'))
for (const lang of languages) {
  if (['zh', 'en'].includes(lang)) continue
  const dict = pack(lang)
  assert.deepEqual(Object.keys(dict).sort(), [...keys].sort(), lang + ' catalog keys')
  for (const [id, value] of Object.entries(dict)) {
    assert(value.trim(), lang + ' ' + id)
    assert.deepEqual(value.match(/\{value\}/g), id.match(/\{value\}/g), lang + ' ' + id)
  }
}
console.log(keys.size + ' messages across ' + languages.length + ' languages')
