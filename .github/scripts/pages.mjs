// Run at publish time. Visitors never need to contact the GitHub API.
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { strict as assert } from 'node:assert'

const pages = ['index', 'en', 'de', 'it', 'pt-BR', 'ru', 'zh-Hans']
const files = ['setup.exe', 'AERO-Player.exe', 'AERO-Windows-x64.zip',
               'AERO-Linux-x64.tar.gz', 'AERO-macOS-arm64.zip', 'SHA256SUMS-all.txt']
const base = 'https://github.com/ElTal74/AeroPlayer/releases/'
function latest(releases) {
  const versions = []
  for (const { tag_name: tag, draft, assets } of releases) {
    const m = /^v(2\.(\d+)\.(\d+))(?:-alpha\.(\d+))?$/.exec(tag)
    if (!m || draft !== false || !files.every(name =>
      assets.some(a => a.name === name && a.state === 'uploaded' && a.size > 0))) continue
    versions.push({ tag, version: m[1], minor: +m[2], patch: +m[3],
      alpha: m[4] === undefined ? Infinity : +m[4] })
  }
  return versions.sort((a,b) => b.minor-a.minor || b.patch-a.patch || b.alpha-a.alpha)[0]
}
function render(html, {tag, version, alpha}) {
  const preview = Number.isFinite(alpha)
  const badge = 'V'+version+(preview ? ' <span>/</span> ALPHA '+alpha : '')
  const label = version+(preview ? ' Alpha '+alpha : '')
  const page = html
    .replace(/(https:\/\/github\.com\/ElTal74\/AeroPlayer\/releases\/(?:tag|download)\/)v2\.\d+\.\d+(?:-alpha\.\d+)?/g, '$1'+tag)
    .replace(/(class="version"><i><\/i> ).*?(<\/a>)/, '$1'+badge+'$2')
    .replace(/(id="downloads".*?<p>)2\.\d+\.\d+(?: Alpha \d+)? · /, (_, start) => start+label+' · ')
  assert(page.includes('class="version"><i></i> '+badge+'</a>'))
  assert(page.includes('<p>'+label+' · '))
  assert(page.includes(base+'tag/'+tag+'"'))
  for (const file of files) assert(page.includes(base+'download/'+tag+'/'+file+'"'), file)
  return page
}

const [folder, manifest] = process.argv.slice(2)
const fixture = tag_name => ({tag_name, draft:false, assets:files.map(name => ({name,state:'uploaded',size:1}))})
const sample = [fixture('v2.0.0-alpha.9'), fixture('v2.0.0-alpha.10'),
  {...fixture('v2.1.0'), draft:true}, {...fixture('v2.2.0'), assets:[]}, fixture('v1.5.0')]
assert.equal(latest(sample).tag, 'v2.0.0-alpha.10')
assert.equal(latest([...sample,fixture('v2.0.0')]).tag, 'v2.0.0')
const release = manifest && latest(JSON.parse(readFileSync(manifest, 'utf8')))
if (manifest) assert(release, 'No complete v2 release with all desktop packages')
for (const name of pages) {
  const path = join(folder, name+'.html')
  const template = readFileSync(path, 'utf8')
  const preview = render(template,latest(sample))
  const stable = render(preview,latest([fixture('v2.0.1')]))
  assert(!stable.includes('releases/download/v2.0.0-alpha.'))
  assert(stable.includes('releases/tag/v1.5.0'))
  const benchmark = /<table class="memory">[\s\S]*?<\/table>/
  assert.equal(stable.match(benchmark)?.[0], template.match(benchmark)?.[0])
  if (release) writeFileSync(path, render(template, release))
}
console.log(pages.length, 'languages verified.', release?.tag ?? 'Dry run.')
