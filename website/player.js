const list = document.querySelector('.tracks')
const player = document.querySelector('audio')
const statusText = document.querySelector('output')
let active
function setPlaying(playing) {
  if (!active) return
  const label = playing ? list.dataset.pause : list.dataset.play
  active.setAttribute('aria-pressed', String(playing))
  active.setAttribute('aria-label', label + ' ' + active.querySelector('b').textContent)
}
function updateBar() {
  if (active) active.style.setProperty('--progress', player.currentTime / player.duration || 0)
}
player.addEventListener('play', () => setPlaying(true))
player.addEventListener('pause', () => setPlaying(false))
player.addEventListener('timeupdate', updateBar)
player.addEventListener('ended', () => {
  player.currentTime = 0
  setPlaying(false)
})
list.addEventListener('click', async event => {
  const button = event.target.closest('button')
  if (!button) return
  statusText.textContent = ''
  if (active === button && !player.paused) {
    player.pause()
    return
  }
  if (active !== button) {
    player.pause()
    setPlaying(false)
    if (active) active.style.removeProperty('--progress')
    active = button
    player.src = button.dataset.file
    player.volume = 0.6
  }
  try {
    await player.play()
  } catch (error) {
    if (error.name !== 'AbortError' && active === button) {
      statusText.textContent = list.dataset.error
      setPlaying(false)
    }
  }
})

// Preserve bookmarks from the previous website.
const formerSections = new Map([
  ['#inicio','top'], ['#capturas','themes'], ['#descargar','downloads'],
  ['#funciones','features'], ['#rendimiento','performance'], ['#preguntas','faq']
])
function openBookmark() {
  const section = formerSections.get(location.hash)
  if (section) document.getElementById(section).scrollIntoView()
}
openBookmark()
window.addEventListener('hashchange', openBookmark)
const menu = document.querySelector('header details')
document.addEventListener('click', e => {
  if (!menu.contains(e.target)) menu.open = false
})
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && menu.open) {
    menu.open = false
    menu.querySelector('summary').focus()
  }
})
