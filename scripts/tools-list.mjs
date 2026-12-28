// Writes the next tools.json: one tool's entry replaced, every other entry kept as it is.
// Usage: node scripts/tools-list.mjs <current tools.json or ''> <next tools.json> <tool> <version> <minLydra> <url> <sig file>
// Fails, and writes nothing, when the version is not higher than the published one.
import { readFileSync, writeFileSync } from 'node:fs'

const [current, next, tool, version, minLydra, url, sig] = process.argv.slice(2)
const parts = v => {
  if (!/^\d+\.\d+\.\d+$/.test(v ?? '')) throw new Error(`not a x.y.z version: ${v}`)
  return v.split('.').map(Number)
}
const higher = (a, b) => {
  const [x, y] = [parts(a), parts(b)]
  const i = x.findIndex((n, k) => n !== y[k])
  return i >= 0 && x[i] > y[i]
}

parts(version)
parts(minLydra)
const list = current ? JSON.parse(readFileSync(current, 'utf8')) : { tools: {} }
const old = list.tools[tool]
if (old && !higher(version, old.version)) throw new Error(`${tool} ${version} is not higher than the published ${old.version}`)
const signature = readFileSync(sig, 'utf8').trim()
if (!signature) throw new Error('the signature is empty')
list.tools[tool] = { version, minLydra, url, signature }
writeFileSync(next, JSON.stringify(list, null, 2) + '\n')
