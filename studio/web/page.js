// The window of Registr in a browser. A server draws nothing: it sends pieces of the window as triangles, and this page puts them on
// the screen; what the person does goes back as lines of text. The other side of both is `studio/src/remote.rs`.
'use strict'

const WORDS = {
  uz: { wait: 'Ulanmoqda…', lost: 'Aloqa uzildi, qayta ulanmoqda…', end: 'Oyna yopildi', again: 'Qayta oçiş', taken: 'Oyna boşqa joyda oçildi', full: 'Server band, birozdan keyin urinib köring', bad: 'Server oynani oça olmadi', old: 'Brauzer eski: WebGL 2 kerak', file: 'Dastur fayl söramoqda', choose: 'Fayl tanlaş' },
  ru: { wait: 'Подключение…', lost: 'Связь прервалась, подключаемся снова…', end: 'Окно закрыто', again: 'Открыть снова', taken: 'Окно открыто в другом месте', full: 'Сервер занят, попробуйте чуть позже', bad: 'Сервер не смог открыть окно', old: 'Браузер устарел: нужен WebGL 2', file: 'Программа просит файл', choose: 'Выбрать файл' },
  en: { wait: 'Connecting…', lost: 'The connection was lost, trying again…', end: 'The window is closed', again: 'Open again', taken: 'The window was opened in another place', full: 'The server is busy, try again a little later', bad: 'The server could not open the window', old: 'The browser is too old: WebGL 2 is needed', file: 'The program asks for a file', choose: 'Choose a file' },
}
const tongue = navigator.language.slice(0, 2).toLowerCase()
const words = WORDS[tongue] || WORDS.en
const canvas = document.getElementById('window')
const letters = document.getElementById('letters')
const note = document.getElementById('note')
const isTouched = matchMedia('(pointer: coarse)').matches

// ---- What the page says over the window ----

function say(text, button) {
  note.hidden = !text
  note.querySelector('p').textContent = text || ''
  note.querySelector('.spin').hidden = Boolean(button)
  const again = note.querySelector('button')
  again.hidden = !button
  again.textContent = words.again
}
note.querySelector('button').onclick = () => { if (pressed) { const own = pressed; pressed = null; say(''); own() } else { sessionStorage.removeItem('window'); connect() } }
let pressed = null
function ask(text, button, act) { say(text, true); note.querySelector('button').textContent = button; pressed = act }

// ---- The line to the server ----

const FIRST_WAIT = 500
const LONGEST_WAIT = 8000
let line = null
let wait = FIRST_WAIT
let isOver = false

function tell(text) { if (line && line.readyState === WebSocket.OPEN) line.send(text) }

function connect() {
  isOver = false
  say(words.wait)
  const own = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/window`)
  own.binaryType = 'arraybuffer'
  line = own
  own.onopen = () => {
    own.send(sessionStorage.getItem('window') || 'new')
    tell(`texture ${gl.getParameter(gl.MAX_TEXTURE_SIZE)}`)
    tell(`tongue ${encodeURIComponent(tongue)}`)
    tell(`dark ${Number(darkness.matches)}`)
    tellSize(true)
  }
  own.onmessage = event => { if (line === own) hear(event.data) }
  own.onclose = event => {
    if (line !== own || isOver) return
    if (event.code === 4000) { isOver = true; say(words.taken, true); return }
    say(words.lost)
    setTimeout(() => { if (line === own) connect() }, wait)
    wait = Math.min(wait * 2, LONGEST_WAIT)
  }
}
// a sign of life: a line that is silent for a minute is taken for a lost one
setInterval(() => tell(''), 20000)
// a phone that has slept does not wait for the next try
document.addEventListener('visibilitychange', () => { if (!document.hidden && !isOver && line.readyState === WebSocket.CLOSED) { wait = FIRST_WAIT; connect() } })

function hear(data) {
  if (typeof data === 'string') {
    if (data.startsWith('name ')) { sessionStorage.setItem('window', data.slice(5)); wait = FIRST_WAIT; return }
    isOver = true
    sessionStorage.removeItem('window')
    say(data === 'end' ? words.end : data === 'bad full' ? words.full : words.bad, true)
    return
  }
  const bytes = new Uint8Array(data)
  if (bytes[0] === 0) new TextDecoder().decode(bytes.subarray(1)).split('\n').forEach(obey)
  else if (bytes[0] === 1) unpack(bytes.subarray(1))
  else keep(bytes.subarray(1))
}

// pictures are unpacked one after another: each stands on the one before
let queue = Promise.resolve()
function unpack(bytes) {
  const plain = new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer()
  const own = line
  queue = queue.then(() => plain).then(buffer => { if (own === line) learn(new Uint8Array(buffer)) }).catch(error => { console.error(error); tell('again') })
}

function obey(order) {
  const [verb, ...rest] = order.split(' ')
  const text = () => decodeURIComponent(rest[0] || '')
  if (verb === 'cursor') canvas.style.cursor = rest[0]
  else if (verb === 'title') document.title = text()
  else if (verb === 'text') isTextUnder = rest[0] === '1'
  else if (verb === 'field') field(rest)
  else if (verb === 'copy') copy(text())
  else if (verb === 'last') isLast = rest[0] === '1'
  else if (verb === 'pick') pick(rest[0] === '1', decodeURIComponent(rest[1] || ''))
  else if (verb === 'open') { if (/^(https?|mailto|tel):/i.test(text())) open(text(), '_blank', 'noopener') }
  else if (verb === 'paste' && navigator.clipboard && navigator.clipboard.readText) navigator.clipboard.readText().then(paste, () => {})
  else if (verb === 'whole' && canvas.requestFullscreen) document.addEventListener('pointerup', () => document.documentElement.requestFullscreen().catch(() => {}), { once: true })
}
function copy(text) {
  const byHand = () => {
    letters.value = text
    letters.select()
    isCopying = true
    document.execCommand('copy')
    isCopying = false
    clear()
  }
  // the clipboard is there only for pages that came over HTTPS
  if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).catch(byHand)
  else byHand()
}

// ---- Files ----

// a message is not longer than the server takes, and three bytes make four letters
const PART = 3 * 256 * 1024
const chooser = Object.assign(document.createElement('input'), { type: 'file' })
let answer = null

function pick(isMany, kinds) {
  Object.assign(chooser, { multiple: isMany, accept: kinds, value: '' })
  answer = true
  // a browser opens its dialog only after a press; a module may have asked later than that
  if (navigator.userActivation && !navigator.userActivation.isActive) ask(words.file, words.choose, () => chooser.click())
  else chooser.click()
}
chooser.addEventListener('change', async () => {
  if (!answer) return
  answer = null
  for (const file of chooser.files) {
    tell(`file ${encodeURIComponent(file.name)}`)
    for (let at = 0; at < file.size; at += PART) {
      const bytes = new Uint8Array(await file.slice(at, at + PART).arrayBuffer())
      let text = ''
      for (let one = 0; one < bytes.length; one += 8192) text += String.fromCharCode(...bytes.subarray(one, one + 8192))
      tell(`part ${btoa(text)}`)
      while (line.bufferedAmount > 4 * PART) await new Promise(done => setTimeout(done, 20))
    }
  }
  tell('picked 1')
})
chooser.addEventListener('cancel', () => { if (answer) { answer = null; tell('picked 0') } })

function keep(bytes) {
  const long = bytes[1] | bytes[2] << 8
  const name = new TextDecoder().decode(bytes.subarray(3, 3 + long))
  const isPrinted = bytes[0] === 1
  // the program for Android has no downloads of its own and prints through the system
  if (window.RegistrDevice) {
    const body = bytes.subarray(3 + long)
    let text = ''
    for (let one = 0; one < body.length; one += 8192) text += String.fromCharCode(...body.subarray(one, one + 8192))
    window.RegistrDevice.give(name, btoa(text), isPrinted)
    return
  }
  const link = URL.createObjectURL(new Blob([bytes.slice(3 + long)], { type: name.endsWith('.pdf') ? 'application/pdf' : 'application/octet-stream' }))
  setTimeout(() => URL.revokeObjectURL(link), 600000)
  // a phone prints from its own window for PDF
  if (isPrinted && !isTouched && navigator.pdfViewerEnabled) {
    const frame = Object.assign(document.createElement('iframe'), { src: link, className: 'print' })
    document.querySelectorAll('.print').forEach(old => old.remove())
    frame.onload = () => { frame.contentWindow.focus(); frame.contentWindow.print() }
    document.body.append(frame)
    return
  }
  const door = Object.assign(document.createElement('a'), { href: link, download: name })
  document.body.append(door)
  door.click()
  door.remove()
}

// ---- Pictures ----

const PIXEL = 8
const TEXEL = 16
const FLOATS = 5
const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'low-power' })
let program, places, sheet, vertices, order
let pieces, clips, entries, textures
let size = [1, 1]
let ground = [0, 0, 0, 255]

function prepare() {
  const shader = (kind, text) => { const own = gl.createShader(kind); gl.shaderSource(own, `#version 300 es\nprecision highp float;\n${text}`); gl.compileShader(own); return own }
  program = gl.createProgram()
  gl.attachShader(program, shader(gl.VERTEX_SHADER, `
    uniform vec2 canvas; uniform vec2 sheet;
    layout(location = 0) in vec2 place; layout(location = 1) in vec2 texel; layout(location = 2) in vec4 colour;
    out vec2 at; out vec4 tint;
    void main() { at = texel / sheet; tint = colour; gl_Position = vec4(place.x * 2.0 / canvas.x - 1.0, 1.0 - place.y * 2.0 / canvas.y, 0.0, 1.0); }`))
  // colours are mixed as egui mixes them: as they are on the screen, already multiplied
  gl.attachShader(program, shader(gl.FRAGMENT_SHADER, 'uniform sampler2D picture; in vec2 at; in vec4 tint; out vec4 colour; void main() { colour = tint * texture(picture, at); }'))
  gl.linkProgram(program)
  gl.useProgram(program)
  places = gl.getUniformLocation(program, 'canvas')
  sheet = gl.getUniformLocation(program, 'sheet')
  vertices = gl.createBuffer()
  order = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, vertices)
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, order)
  gl.enableVertexAttribArray(0)
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, FLOATS * 4, 0)
  gl.enableVertexAttribArray(1)
  gl.vertexAttribPointer(1, 2, gl.FLOAT, false, FLOATS * 4, 8)
  gl.enableVertexAttribArray(2)
  gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, FLOATS * 4, 16)
  gl.enable(gl.BLEND)
  gl.blendFuncSeparate(gl.ONE, gl.ONE_MINUS_SRC_ALPHA, gl.ONE_MINUS_DST_ALPHA, gl.ONE)
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
  forget()
}
function forget() {
  if (textures) textures.forEach(texture => gl.deleteTexture(texture.own))
  ;[pieces, clips, entries, textures] = [[], [], [], new Map()]
}
canvas.addEventListener('webglcontextlost', event => event.preventDefault())
canvas.addEventListener('webglcontextrestored', () => { textures = null; prepare(); tell('again') })

function learn(bytes) {
  let at = 0
  const count = () => { let number = 0; let shift = 1; let byte; do { byte = bytes[at++]; number += (byte & 0x7f) * shift; shift *= 128 } while (byte & 0x80); return number }
  const step = () => { const number = count(); return number % 2 ? -(number + 1) / 2 : number / 2 }
  const steps = amount => { const all = new Int32Array(amount); let last = 0; for (let one = 0; one < amount; one++) { last += step(); all[one] = last } return all }
  const colour = () => [bytes[at++], bytes[at++], bytes[at++], bytes[at++]]

  const number = count()
  if (count()) forget()
  size = [count(), count()]
  ground = colour()

  for (let left = count(); left > 0; left--) {
    const [id, flags, x, y, wide, high] = [count(), count(), count(), count(), count(), count()]
    const pixels = bytes.subarray(at, at += wide * high * 4)
    if (flags & 1 || !textures.has(id)) {
      if (textures.has(id)) gl.deleteTexture(textures.get(id).own)
      const own = gl.createTexture()
      gl.bindTexture(gl.TEXTURE_2D, own)
      const way = flags & 2 ? gl.LINEAR : gl.NEAREST
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, way)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, way)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, wide, high, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
      textures.set(id, { own, wide, high })
    } else {
      gl.bindTexture(gl.TEXTURE_2D, textures.get(id).own)
      gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, wide, high, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    }
  }
  for (let left = count(); left > 0; left--) {
    const [texture, corners, amount] = [count(), count(), count()]
    const [xs, ys, us, vs] = [steps(corners), steps(corners), steps(corners), steps(corners)]
    const tints = new Uint32Array(bytes.slice(at, at += corners * 4).buffer)
    pieces.push({ texture, corners, xs, ys, us, vs, tints, order: steps(amount) })
  }
  for (let left = count(); left > 0; left--) clips.push([step(), step(), step(), step()])

  const [head, tail, amount] = [count(), count(), count()]
  const [which, under, lefts, tops] = [steps(amount), steps(amount), steps(amount), steps(amount)]
  const between = Array.from(which, (piece, one) => [piece, under[one], lefts[one], tops[one]])
  entries = [...entries.slice(0, head), ...between, ...entries.slice(entries.length - tail)]
  requestAnimationFrame(paint)
  tell(`seen ${number}`)
  if (!isOver && !pressed) say('')
}

function paint() {
  if (canvas.width !== size[0] || canvas.height !== size[1]) {
    ;[canvas.width, canvas.height] = size
    canvas.style.width = `${size[0] / devicePixelRatio}px`
    canvas.style.height = `${size[1] / devicePixelRatio}px`
  }
  let corners = 0
  let amount = 0
  for (const [piece] of entries) { corners += pieces[piece].corners; amount += pieces[piece].order.length }
  const floats = new Float32Array(corners * FLOATS)
  const tints = new Uint32Array(floats.buffer)
  const indices = new Uint32Array(amount)
  const parts = []
  let corner = 0
  let index = 0
  for (const [which, clip, left, top] of entries) {
    const piece = pieces[which]
    const last = parts[parts.length - 1]
    if (last && last.clip === clip && last.texture === piece.texture) last.amount += piece.order.length
    else parts.push({ clip, texture: piece.texture, from: index, amount: piece.order.length })
    for (const own of piece.order) indices[index++] = own + corner
    for (let one = 0; one < piece.corners; one++) {
      const at = (corner + one) * FLOATS
      floats[at] = left + piece.xs[one] / PIXEL
      floats[at + 1] = top + piece.ys[one] / PIXEL
      floats[at + 2] = piece.us[one] / TEXEL
      floats[at + 3] = piece.vs[one] / TEXEL
      tints[at + 4] = piece.tints[one]
    }
    corner += piece.corners
  }
  gl.viewport(0, 0, size[0], size[1])
  gl.disable(gl.SCISSOR_TEST)
  gl.clearColor(ground[0] / 255, ground[1] / 255, ground[2] / 255, 1)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.enable(gl.SCISSOR_TEST)
  gl.uniform2f(places, size[0], size[1])
  gl.bufferData(gl.ARRAY_BUFFER, floats, gl.STREAM_DRAW)
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STREAM_DRAW)
  for (const part of parts) {
    const texture = textures.get(part.texture)
    if (!texture) continue
    const [x0, y0, x1, y1] = clips[part.clip]
    gl.scissor(x0, size[1] - y1, x1 - x0, y1 - y0)
    gl.bindTexture(gl.TEXTURE_2D, texture.own)
    gl.uniform2f(sheet, texture.wide, texture.high)
    gl.drawElements(gl.TRIANGLES, part.amount, gl.UNSIGNED_INT, part.from * 4)
  }
}

// ---- The size and the colours ----

const darkness = matchMedia('(prefers-color-scheme: dark)')
darkness.addEventListener('change', () => tell(`dark ${Number(darkness.matches)}`))
let lastSize = ''
function tellSize(isAnyway) {
  const style = getComputedStyle(canvas)
  const [left, top] = [parseFloat(style.left) || 0, parseFloat(style.top) || 0]
  // the keyboard of a phone takes a part of the window
  const seen = window.visualViewport
  const high = Math.min(innerHeight, seen ? seen.height * seen.scale : innerHeight) - top
  const now = `size ${innerWidth - 2 * left} ${high} ${devicePixelRatio}`
  if (isAnyway || now !== lastSize) tell(lastSize = now)
}
addEventListener('resize', () => tellSize())
if (window.visualViewport) visualViewport.addEventListener('resize', () => { scrollTo(0, 0); tellSize() })

// ---- The pointer and fingers ----

const held = event => event.altKey | event.ctrlKey << 1 | event.shiftKey << 2 | event.metaKey << 3
const place = event => { const own = canvas.getBoundingClientRect(); return `${(event.clientX - own.left).toFixed(2)} ${(event.clientY - own.top).toFixed(2)}` }
let isTextUnder = false

let wanted = null
function move(event) {
  if (!wanted) requestAnimationFrame(() => { if (wanted) tell(wanted); wanted = null })
  wanted = `move ${place(event)}`
}
function settle() { if (wanted) tell(wanted); wanted = null }
canvas.addEventListener('mousemove', move)
canvas.addEventListener('mousedown', event => {
  event.preventDefault()
  settle()
  letters.focus({ preventScroll: true })
  tell(`down ${place(event)} ${event.button} ${held(event)}`)
})
addEventListener('mouseup', event => { settle(); tell(`up ${place(event)} ${event.button} ${held(event)}`) })
addEventListener('mousemove', event => { if (event.buttons && event.target !== canvas) move(event) })
canvas.addEventListener('mouseleave', event => { if (!event.buttons) { wanted = null; tell('gone') } })
canvas.addEventListener('contextmenu', event => event.preventDefault())
canvas.addEventListener('wheel', event => {
  event.preventDefault()
  tell(`wheel ${-event.deltaX} ${-event.deltaY} ${event.deltaMode === 1 ? 'line' : 'point'} ${held(event)}`)
}, { passive: false })

// a finger keeps a small number of its own; the first one is the pointer
const fingers = new Map()
function touch(phase, event) {
  event.preventDefault()
  for (const one of event.changedTouches) {
    if (phase === 'start') { let free = 0; while ([...fingers.values()].includes(free)) free++; fingers.set(one.identifier, free) }
    const finger = fingers.get(one.identifier)
    if (finger === undefined) continue
    tell(`touch ${finger} ${phase} ${place(one)} ${Number(finger === 0)}`)
    if (phase === 'end' || phase === 'cancel') fingers.delete(one.identifier)
  }
  // iPhone shows its keyboard only while a finger is being lifted: by then the server has said what is under it
  if (phase === 'end') { if (isTextUnder) letters.focus({ preventScroll: true }); else if (!hasField) letters.blur() }
}
for (const [name, phase] of [['touchstart', 'start'], ['touchmove', 'move'], ['touchend', 'end'], ['touchcancel', 'cancel']]) canvas.addEventListener(name, event => touch(phase, event), { passive: false })

// ---- The button of a phone that goes back ----

let isLast = true
/** True: there is nowhere to go back, the program may leave the window. */
window.registrBack = () => { if (!isLast) tell('back'); return isLast }
// in a browser one step of its history stands for the whole window
if (isTouched && !window.RegistrDevice) {
  addEventListener('pointerup', () => { if (history.state !== 'window') history.pushState('window', '') })
  addEventListener('popstate', () => { if (window.registrBack()) history.back(); else history.pushState('window', '') })
}

// ---- Letters and keys ----

// a keyboard of a phone tells about its Backspace only when there is something to take away
const REST = '\u00a0\u00a0'
let hasField = false
let isComposed = false
let isCopying = false
function clear() { letters.value = isTouched ? REST : ''; letters.setSelectionRange(letters.value.length, letters.value.length) }

function field(at) {
  hasField = at.length > 1
  if (hasField) {
    // windows that offer letters stand beside the cursor
    const own = canvas.getBoundingClientRect()
    letters.style.left = `${Math.min(own.left + Number(at[0]), innerWidth - 2)}px`
    letters.style.top = `${Math.min(own.top + Number(at[1]), innerHeight - 20)}px`
  }
  if (isTouched) { if (hasField) letters.focus({ preventScroll: true }); else letters.blur() } else letters.focus({ preventScroll: true })
}
function paste(text) { if (text) tell(`paste ${encodeURIComponent(text)}`) }

// keys the browser keeps for itself
const OWN_KEYS = new Set(['F11', 'F12'])
letters.addEventListener('keydown', event => {
  if (event.isComposing || event.key === 'Process' || event.key === 'Unidentified' || OWN_KEYS.has(event.key)) return
  if (['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) { tell(`held ${held(event)}`); return }
  const isOrder = event.ctrlKey || event.metaKey || event.altKey
  // what is cut, copied and pasted comes in events of its own
  if ((event.ctrlKey || event.metaKey) && ['KeyC', 'KeyX', 'KeyV'].includes(event.code)) return
  if (event.shiftKey && event.code === 'Insert') return
  tell(`key ${encodeURIComponent(event.key)} ${event.code || '-'} ${event.repeat ? 'repeat' : 'down'} ${held(event)}`)
  // AltGr writes letters, and Windows calls it Ctrl+Alt
  const isLetter = event.key.length === 1 && (!isOrder || event.getModifierState('AltGraph'))
  if (!isLetter) event.preventDefault()
})
letters.addEventListener('keyup', event => {
  if (['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) { tell(`held ${held(event)}`); return }
  if (event.key !== 'Process' && event.key !== 'Unidentified') tell(`key ${encodeURIComponent(event.key)} ${event.code || '-'} up ${held(event)}`)
})
letters.addEventListener('compositionstart', () => { isComposed = true })
letters.addEventListener('compositionupdate', event => tell(`compose ${encodeURIComponent(event.data)}`))
letters.addEventListener('compositionend', event => { isComposed = false; tell(`composed ${encodeURIComponent(event.data)}`); clear() })
letters.addEventListener('input', event => {
  if (isComposed || event.isComposing || event.inputType === 'insertCompositionText') return
  if (event.inputType === 'deleteContentBackward') { tell('key Backspace Backspace down 0'); tell('key Backspace Backspace up 0') }
  else if (event.inputType === 'insertLineBreak') { tell('key Enter Enter down 0'); tell('key Enter Enter up 0') }
  else if (event.data) tell(`text ${encodeURIComponent(event.data)}`)
  clear()
})
for (const name of ['copy', 'cut']) letters.addEventListener(name, event => { if (!isCopying) { event.preventDefault(); tell(name) } })
letters.addEventListener('paste', event => { event.preventDefault(); paste(event.clipboardData.getData('text/plain')) })
addEventListener('focus', () => { if (!isTouched) letters.focus({ preventScroll: true }) })
addEventListener('blur', () => tell('held 0'))

// ---- The beginning ----

if (gl && window.DecompressionStream) { prepare(); clear(); connect(); if (!isTouched) letters.focus() } else { say(words.old); note.querySelector('.spin').hidden = true }
